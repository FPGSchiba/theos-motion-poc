//! The Python class that owns a batch.

use std::sync::{Mutex, MutexGuard, PoisonError};

use motion_env::{Batch, BatchError, StepOutput, default_threads};
use motion_formats::layout;
use numpy::{PyArray1, PyArray2, PyArrayMethods, PyUntypedArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::errors::{Call, closed, to_python};
use crate::tasks::{Task, find};

/// What a step returns: observations, rewards, terminations, truncations, reward terms, final
/// observations, and whether any episode ended.
type StepArrays<'py> = (
    Bound<'py, PyArray2<f32>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<bool>>,
    Bound<'py, PyArray1<bool>>,
    Bound<'py, PyArray2<f32>>,
    Bound<'py, PyArray2<f32>>,
    bool,
);

/// What the lock guards: the batch, and what stays readable without it.
struct Held {
    /// `None` once closed.
    batch: Option<Batch>,
    /// The base seed the batch had when it was closed.
    last_seed: Option<u64>,
}

/// A batch of environments; `motion_bridge.BridgeVectorEnv` is the interface to use.
///
/// Every array it returns is new and belongs to Python. Calls from several Python threads take
/// turns. The lock is only ever taken while the GIL is released: a thread that waited for it with
/// the GIL could keep the thread that holds it from finishing.
#[pyclass(frozen, module = "motion_bridge._native")]
pub struct NativeBatch {
    held: Mutex<Held>,
    /// The number of environments.
    #[pyo3(get)]
    num_envs: usize,
    /// The number of threads that step them.
    #[pyo3(get)]
    threads: usize,
    /// The layout as the JSON text of its file.
    #[pyo3(get)]
    layout_json: String,
    /// The physics settings as JSON text; `None` when no Rapier world takes part.
    #[pyo3(get)]
    physics_json: Option<String>,
    /// The names of the reward terms, in order.
    #[pyo3(get)]
    reward_terms: Vec<String>,
    /// How many numbers an observation has.
    #[pyo3(get)]
    observation_size: usize,
    /// How many numbers an action has.
    #[pyo3(get)]
    action_size: usize,
}

/// Builds a batch of `num_envs` environments of the task called `task`; `None` as `threads` is one
/// thread per logical processor.
///
/// It needs no GIL, so a module's function should release it around this call.
///
/// # Errors
/// A `ValueError` for an unknown task, a config the task refuses, a number that is 0 or too large,
/// and environments that cannot be built or do not fit together; a `RuntimeError` when the threads
/// cannot be started.
pub fn make_batch(
    tasks: &[Task],
    task: &str,
    num_envs: usize,
    config: &str,
    threads: Option<usize>,
) -> PyResult<NativeBatch> {
    let task = find(tasks, task)?;
    let factory = (task.factory)(config)
        .map_err(|error| PyValueError::new_err(format!("task `{}`: {error}", task.name)))?;
    Batch::new(factory, num_envs, threads.unwrap_or_else(default_threads))
        .and_then(NativeBatch::new)
        .map_err(|error| to_python(&error, Call::Make))
}

impl NativeBatch {
    /// Reads what never changes once, so that only calls on the environments need the lock.
    fn new(batch: Batch) -> Result<Self, BatchError> {
        let physics_json = batch
            .physics()
            .map(|settings| settings.to_json().map_err(BatchError::Physics))
            .transpose()?;
        Ok(Self {
            num_envs: batch.num_envs(),
            threads: batch.threads(),
            layout_json: layout::save(batch.layout()).map_err(BatchError::Layout)?,
            physics_json,
            reward_terms: batch.reward_terms().to_vec(),
            observation_size: batch.layout().observation_size(),
            action_size: batch.layout().action_size(),
            held: Mutex::new(Held {
                batch: Some(batch),
                last_seed: None,
            }),
        })
    }

    /// Takes the lock; only call it while the GIL is released.
    ///
    /// The batch catches the panics of its environments, except when one is dropped. That happens
    /// in a rebuild, and the batch still counts as failed then, so it can be used after the panic.
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `f` on the batch with the GIL released.
    fn run<T: Send>(
        &self,
        py: Python<'_>,
        f: impl FnOnce(&mut Batch) -> Result<T, BatchError> + Send,
    ) -> PyResult<T> {
        py.detach(|| match self.lock().batch.as_mut() {
            Some(batch) => f(batch).map_err(|error| to_python(&error, Call::Run)),
            None => Err(closed()),
        })
    }

    /// Copies the actions while the GIL is held, so that no other Python thread can change them
    /// during the step.
    fn copy_actions(&self, actions: &Bound<'_, PyArray2<f32>>) -> PyResult<Vec<f32>> {
        let expected = [self.num_envs, self.action_size];
        if actions.shape() != expected {
            return Err(PyValueError::new_err(format!(
                "actions has the shape {:?}, {expected:?} is needed",
                actions.shape()
            )));
        }
        // `as_slice` also takes Fortran order, in which the numbers would be mixed up.
        if !actions.is_c_contiguous() {
            return Err(PyValueError::new_err("actions must be C-contiguous"));
        }
        Ok(actions.try_readonly()?.as_slice()?.to_vec())
    }
}

#[pymethods]
impl NativeBatch {
    /// Starts an episode in every environment and returns the observations.
    ///
    /// A seed becomes the base seed and starts at episode 0; `None` goes on with the next episodes.
    #[pyo3(signature = (seed))]
    fn reset<'py>(
        &self,
        py: Python<'py>,
        seed: Option<u64>,
    ) -> PyResult<Bound<'py, PyArray2<f32>>> {
        let observations =
            PyArray2::<f32>::zeros(py, [self.num_envs, self.observation_size], false);
        {
            let mut write = observations.try_readwrite()?;
            let numbers = write.as_slice_mut()?;
            self.run(py, |batch| batch.reset(seed, numbers))?;
        }
        Ok(observations)
    }

    /// Steps every environment once with C-contiguous actions in -1..1.
    ///
    /// Rows of the final observations have a meaning only where an episode ended.
    fn step<'py>(
        &self,
        py: Python<'py>,
        actions: &Bound<'py, PyArray2<f32>>,
    ) -> PyResult<StepArrays<'py>> {
        let actions = self.copy_actions(actions)?;
        let n = self.num_envs;
        let observations = PyArray2::<f32>::zeros(py, [n, self.observation_size], false);
        let rewards = PyArray1::<f64>::zeros(py, n, false);
        let terminated = PyArray1::<bool>::zeros(py, n, false);
        let truncated = PyArray1::<bool>::zeros(py, n, false);
        let reward_terms = PyArray2::<f32>::zeros(py, [n, self.reward_terms.len()], false);
        let finals = PyArray2::<f32>::zeros(py, [n, self.observation_size], false);
        let any_ended = {
            let mut observations = observations.try_readwrite()?;
            let mut rewards = rewards.try_readwrite()?;
            let mut terminated = terminated.try_readwrite()?;
            let mut truncated = truncated.try_readwrite()?;
            let mut reward_terms = reward_terms.try_readwrite()?;
            let mut finals = finals.try_readwrite()?;
            let out = StepOutput {
                observations: observations.as_slice_mut()?,
                reward_terms: reward_terms.as_slice_mut()?,
                rewards: rewards.as_slice_mut()?,
                terminated: terminated.as_slice_mut()?,
                truncated: truncated.as_slice_mut()?,
                final_observations: finals.as_slice_mut()?,
            };
            self.run(py, |batch| batch.step(&actions, out))?
        };
        Ok((
            observations,
            rewards,
            terminated,
            truncated,
            reward_terms,
            finals,
            any_ended,
        ))
    }

    /// Drops the environments and the threads; closing twice does nothing.
    fn close(&self, py: Python<'_>) {
        py.detach(|| {
            let mut held = self.lock();
            let batch = held.batch.take();
            if let Some(batch) = &batch {
                held.last_seed = batch.base_seed();
            }
            // The lock is free while the environments are dropped.
            drop(held);
            drop(batch);
        });
    }

    /// The base seed in use, also after `close`; `None` before the first reset.
    #[getter]
    fn base_seed(&self, py: Python<'_>) -> Option<u64> {
        py.detach(|| {
            let held = self.lock();
            held.batch.as_ref().map_or(held.last_seed, Batch::base_seed)
        })
    }
}
