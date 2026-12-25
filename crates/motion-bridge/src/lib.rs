//! The native module of `motion_bridge`: the batch of environments, seen from Python.
//!
//! [`make_batch`] builds a [`NativeBatch`] for a task of a list. The shipped list is [`TASKS`];
//! the stand-in of the tests has a module and a list of its own and uses the same function.

mod batch;
mod errors;
mod tasks;

use pyo3::prelude::*;

pub use batch::{NativeBatch, make_batch};
pub use tasks::{TASKS, Task};

/// The extension module `motion_bridge._native`.
///
/// As a `submodule` it has no entry point for Python; the feature `extension` gives it one.
/// It is public in Rust only so that it counts as used, and is linted, without that feature too.
#[cfg_attr(feature = "extension", pymodule)]
#[cfg_attr(not(feature = "extension"), pymodule(submodule))]
pub mod _native {
    use pyo3::prelude::*;

    #[pymodule_export]
    use super::NativeBatch;

    /// Builds a batch of a shipped task.
    ///
    /// # Errors
    /// Those of [`make_batch`](super::make_batch).
    #[pyfunction]
    #[pyo3(signature = (task, num_envs, config, threads))]
    pub fn make_batch(
        py: Python<'_>,
        task: &str,
        num_envs: usize,
        config: &str,
        threads: Option<usize>,
    ) -> PyResult<NativeBatch> {
        py.detach(|| super::make_batch(super::TASKS, task, num_envs, config, threads))
    }
}
