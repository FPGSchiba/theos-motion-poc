//! The native module of `motion_bridge_standin`: a stand-in environment for the bridge's tests.
//!
//! Synthetic: it simulates nothing. Every number it gives can be computed from the seed, the step
//! and the action, and its config makes episodes end and environments fail on demand.

mod bench;
mod config;
mod environment;

use motion_bridge_native::Task;
use pyo3::prelude::*;

const TASKS: &[Task] = &[Task {
    name: "standin",
    factory: environment::factory,
}];

/// The extension module `motion_bridge_standin._native`.
#[pymodule]
mod _native {
    use std::path::PathBuf;

    use motion_bridge_native::NativeBatch;
    use pyo3::exceptions::{PyRuntimeError, PyValueError};
    use pyo3::prelude::*;

    /// Builds a batch of stand-ins.
    #[pyfunction]
    #[pyo3(signature = (task, num_envs, config, threads))]
    fn make_batch(
        py: Python<'_>,
        task: &str,
        num_envs: usize,
        config: &str,
        threads: Option<usize>,
    ) -> PyResult<NativeBatch> {
        py.detach(|| {
            motion_bridge_native::make_batch(super::TASKS, task, num_envs, config, threads)
        })
    }

    /// Checks that the stand-in with this config keeps the promises of an environment; raises
    /// `RuntimeError` with the violation.
    #[pyfunction]
    fn check_conformance(py: Python<'_>, config: &str) -> PyResult<()> {
        py.detach(|| {
            let factory = super::environment::factory(config)
                .map_err(|error| PyValueError::new_err(error.to_string()))?;
            motion_env::conformance::check(&factory)
                .map_err(|violation| PyRuntimeError::new_err(violation.to_string()))
        })
    }

    /// Writes the results file of the bench: one value of `steps_per_second` for each pair of
    /// threads and steps per second, at `num_envs` environments.
    ///
    /// `args` is the command line to record and `repo` the repository whose commit is recorded.
    /// Raises `ValueError` for values that do not validate (nothing is written then), `OSError`
    /// when the file cannot be written and `RuntimeError` when the provenance cannot be collected.
    #[pyfunction]
    fn write_bench(
        py: Python<'_>,
        out: PathBuf,
        args: Vec<String>,
        repo: PathBuf,
        seed: u64,
        num_envs: usize,
        steps_per_second: Vec<(usize, f64)>,
    ) -> PyResult<()> {
        py.detach(move || {
            super::bench::write_bench(&out, &args, &repo, seed, num_envs, &steps_per_second)
        })
    }
}
