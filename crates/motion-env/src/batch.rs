//! N environments stepped in parallel on a pool of threads of their own.

use motion_formats::layout::Layout;
use motion_formats::physics::PhysicsSettings;
use rayon::prelude::*;

use crate::error::{BatchError, Cause, Failure};
use crate::shape::Shape;
use crate::slot::{Row, Slot, guard};
use crate::{Environment, Factory};

/// One thread per logical processor; 1 when the number is unknown.
#[must_use]
pub fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}

/// The arrays a step writes, row by row, one row per environment.
pub struct StepOutput<'a> {
    /// The observation after the step, or of the new episode when this one ended.
    pub observations: &'a mut [f32],
    /// One reward per term and environment.
    pub reward_terms: &'a mut [f32],
    /// The sum of the terms of each environment.
    pub rewards: &'a mut [f64],
    /// Whether the episode ended inside the task.
    pub terminated: &'a mut [bool],
    /// Whether the episode ended from outside.
    pub truncated: &'a mut [bool],
    /// The last observation of an episode that ended; other rows are left as they were.
    pub final_observations: &'a mut [f32],
}

/// N environments of one factory, stepped in parallel with seeds, restarts and failure handling.
pub struct Batch {
    factory: Factory,
    pool: rayon::ThreadPool,
    shape: Shape,
    slots: Vec<Slot>,
    base_seed: Option<u64>,
    started: bool,
    failed: Option<String>,
}

pub(crate) type Built = Result<Box<dyn Environment>, BatchError>;

pub(crate) fn build_one(factory: &Factory, index: usize) -> Built {
    let cause = match guard(|| factory(index)) {
        Ok(Ok(env)) => return Ok(env),
        Ok(Err(error)) => Cause::Error(error),
        Err(text) => Cause::Panic(text),
    };
    Err(BatchError::Build { env: index, cause })
}

/// Builds the environments of `range` on the pool; the error of the lowest index wins.
fn build_range(
    pool: &rayon::ThreadPool,
    factory: &Factory,
    range: std::ops::Range<usize>,
) -> Result<Vec<Box<dyn Environment>>, BatchError> {
    let built: Vec<Built> = pool.install(|| {
        range
            .into_par_iter()
            .map(|index| build_one(factory, index))
            .collect()
    });
    built.into_iter().collect()
}

fn expect_size(what: &'static str, expected: usize, found: usize) -> Result<(), BatchError> {
    if expected == found {
        Ok(())
    } else {
        Err(BatchError::Size {
            what,
            expected,
            found,
        })
    }
}

fn product(a: usize, b: usize) -> Result<usize, BatchError> {
    a.checked_mul(b).ok_or(BatchError::TooLarge)
}

/// A vector with room for `n` items, or `TooLarge` when memory has none.
fn reserve<T>(n: usize) -> Result<Vec<T>, BatchError> {
    let mut items = Vec::new();
    items
        .try_reserve_exact(n)
        .map_err(|_| BatchError::TooLarge)?;
    Ok(items)
}

/// Checks that every array of a step fits in memory, as a count and in bytes, and that the
/// vectors of the batch can be allocated; nothing is built before this holds.
fn check_room(shape: &Shape, n: usize) -> Result<(), BatchError> {
    let arrays = [
        (shape.observation_size, size_of::<f32>()),
        (shape.action_size, size_of::<f32>()),
        (shape.reward_terms.len(), size_of::<f32>()),
        (1, size_of::<f64>()),
    ];
    for (per_env, item) in arrays {
        let bytes = product(product(per_env, n)?, item)?;
        if isize::try_from(bytes).is_err() {
            return Err(BatchError::TooLarge);
        }
    }
    // Only tried here: the vectors of the batch are reserved where they are filled.
    reserve::<Slot>(n)?;
    reserve::<Box<dyn Environment>>(n)?;
    reserve::<Built>(n)?;
    Ok(())
}

impl Batch {
    /// Builds `num_envs` environments on a pool of `threads` threads of the batch's own.
    ///
    /// # Errors
    /// [`BatchError`] when the sizes are 0 or too large, the pool cannot be built, an environment
    /// cannot be built or is invalid, or the environments differ in layout, reward terms or
    /// physics settings.
    pub fn new(factory: Factory, num_envs: usize, threads: usize) -> Result<Self, BatchError> {
        if num_envs == 0 {
            return Err(BatchError::NoEnvironments);
        }
        if threads == 0 {
            return Err(BatchError::NoThreads);
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(BatchError::Pool)?;
        // Environment 0 first: its shape says whether the arrays can exist at all.
        let first = build_one(&factory, 0)?;
        let shape = Shape::of(first.as_ref())?;
        check_room(&shape, num_envs)?;
        let mut envs = reserve(num_envs)?;
        envs.push(first);
        envs.extend(build_range(&pool, &factory, 1..num_envs)?);
        for (index, env) in envs.iter().enumerate() {
            shape.check(index, env.as_ref())?;
        }
        let mut slots = reserve(num_envs)?;
        let new_slot = |(index, env)| Slot::new(index, env, shape.action_size);
        slots.extend(envs.into_iter().enumerate().map(new_slot));
        Ok(Self {
            factory,
            pool,
            shape,
            slots,
            base_seed: None,
            started: false,
            failed: None,
        })
    }

    /// Starts the first or the next episode of every environment, and writes the observations.
    ///
    /// `Some(seed)` sets the base seed and starts again at episode 0; `None` goes on with the next
    /// episode. After a failure every environment is built anew first and the counters are kept.
    ///
    /// # Errors
    /// [`BatchError`] for a wrong size, `None` before any seed, a failed rebuild or an
    /// environment that fails; after the last two the batch stays failed. A rebuild that fails
    /// keeps what was set before it: the new base seed, and counters of 0 for `Some(seed)`.
    pub fn reset(&mut self, seed: Option<u64>, observations: &mut [f32]) -> Result<(), BatchError> {
        let size = product(self.shape.observation_size, self.slots.len())?;
        expect_size("observations", size, observations.len())?;
        let base = match (seed, self.base_seed) {
            (Some(seed), _) => {
                self.base_seed = Some(seed);
                self.slots.iter_mut().for_each(|slot| slot.next_episode = 0);
                seed
            }
            (None, Some(base)) => base,
            (None, None) => return Err(BatchError::NoSeed),
        };
        if self.failed.is_some() {
            self.rebuild()?;
        }
        let shape = &self.shape;
        let results: Vec<Result<(), Failure>> = self.pool.install(|| {
            self.slots
                .par_iter_mut()
                .zip(observations.par_chunks_exact_mut(shape.observation_size))
                .map(|(slot, row)| slot.start_episode(shape, base, row))
                .collect()
        });
        self.finish(results.into_iter().collect())?;
        self.started = true;
        Ok(())
    }

    /// Steps every environment once; returns whether any episode ended.
    ///
    /// An episode that ended is replaced in the same step: its last observation goes to the final
    /// row and the observation row holds the first of the next episode.
    ///
    /// # Errors
    /// [`BatchError`] for a wrong size, a batch that is not reset or has failed, or an action that
    /// is not finite; the batch is unchanged then. An environment that fails fails the batch
    /// after every environment has finished its step; the lowest index is reported.
    pub fn step(&mut self, actions: &[f32], out: StepOutput<'_>) -> Result<bool, BatchError> {
        self.check_step(actions, &out)?;
        let base = self.base_seed.ok_or(BatchError::NoSeed)?;
        let shape = &self.shape;
        let StepOutput {
            observations,
            reward_terms,
            rewards,
            terminated,
            truncated,
            final_observations,
        } = out;
        let results: Vec<Result<bool, Failure>> = self.pool.install(|| {
            self.slots
                .par_iter_mut()
                .zip(actions.par_chunks_exact(shape.action_size))
                .zip(observations.par_chunks_exact_mut(shape.observation_size))
                .zip(reward_terms.par_chunks_exact_mut(shape.reward_terms.len()))
                .zip(rewards.par_iter_mut())
                .zip(terminated.par_iter_mut().zip(truncated.par_iter_mut()))
                .zip(final_observations.par_chunks_exact_mut(shape.observation_size))
                .map(
                    |((((((slot, output), observation), terms), reward), (term, trunc)), last)| {
                        let mut row = Row {
                            output,
                            observation,
                            terms,
                            reward,
                            terminated: term,
                            truncated: trunc,
                            final_observation: last,
                        };
                        slot.step(shape, base, &mut row)
                    },
                )
                .collect()
        });
        let mut ended = false;
        let mut first = None;
        for result in results {
            match result {
                Ok(end) => ended |= end,
                Err(failure) => first = first.or(Some(failure)),
            }
        }
        self.finish(first.map_or(Ok(()), Err))?;
        Ok(ended)
    }

    /// Sizes, state and actions, before anything is stepped.
    fn check_step(&self, actions: &[f32], out: &StepOutput<'_>) -> Result<(), BatchError> {
        let n = self.slots.len();
        let shape = &self.shape;
        let observations = product(shape.observation_size, n)?;
        expect_size("actions", product(shape.action_size, n)?, actions.len())?;
        expect_size("observations", observations, out.observations.len())?;
        let terms = product(shape.reward_terms.len(), n)?;
        expect_size("reward terms", terms, out.reward_terms.len())?;
        expect_size("rewards", n, out.rewards.len())?;
        expect_size("terminated", n, out.terminated.len())?;
        expect_size("truncated", n, out.truncated.len())?;
        expect_size(
            "final observations",
            observations,
            out.final_observations.len(),
        )?;
        if let Some(text) = &self.failed {
            return Err(BatchError::StillFailed(text.clone()));
        }
        if !self.started {
            return Err(BatchError::NotReset);
        }
        match actions.iter().position(|x| !x.is_finite()) {
            None => Ok(()),
            Some(at) => {
                let (env, within) = (at / shape.action_size, at % shape.action_size);
                let (term, component) = shape.action_name(within);
                Err(BatchError::Action {
                    env,
                    term,
                    component,
                })
            }
        }
    }

    /// Keeps the text of a failure, so later calls repeat it, and clears an old one on success.
    fn finish(&mut self, result: Result<(), Failure>) -> Result<(), BatchError> {
        match result {
            Ok(()) => {
                self.failed = None;
                Ok(())
            }
            Err(failure) => {
                self.failed = Some(failure.to_string());
                Err(BatchError::Failed(failure))
            }
        }
    }

    /// Builds every environment anew and keeps the counters; on an error nothing changes.
    fn rebuild(&mut self) -> Result<(), BatchError> {
        let envs = build_range(&self.pool, &self.factory, 0..self.slots.len())?;
        for (index, env) in envs.iter().enumerate() {
            self.shape.check(index, env.as_ref())?;
        }
        for (slot, env) in self.slots.iter_mut().zip(envs) {
            slot.env = env;
        }
        Ok(())
    }

    /// The layout every environment has.
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.shape.layout
    }

    /// The names of the reward terms.
    #[must_use]
    pub fn reward_terms(&self) -> &[String] {
        &self.shape.reward_terms
    }

    /// The physics settings every environment has; `None` when no Rapier world takes part.
    #[must_use]
    pub fn physics(&self) -> Option<&PhysicsSettings> {
        self.shape.physics.as_ref()
    }

    /// The number of environments.
    #[must_use]
    pub fn num_envs(&self) -> usize {
        self.slots.len()
    }

    /// The number of threads of the pool, as the pool reports it: the size it was built with,
    /// which can differ from the number asked for.
    #[must_use]
    pub fn threads(&self) -> usize {
        self.pool.current_num_threads()
    }

    /// The base seed in use, once one is given; it stays readable after a failed reset.
    #[must_use]
    pub fn base_seed(&self) -> Option<u64> {
        self.base_seed
    }
}
