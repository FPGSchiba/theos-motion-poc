//! The native module of `motion_bridge_standin`: a stand-in environment for the bridge's tests.
//!
//! Synthetic: it simulates nothing. Every number it gives can be computed from the seed, the step
//! and the action, and its config makes episodes end and environments fail on demand.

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
}
