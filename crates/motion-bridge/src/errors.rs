//! The one place that turns errors of the batch into Python exceptions (phase spec P05, §5.6).

use motion_env::BatchError;
use pyo3::PyErr;
use pyo3::exceptions::{PyRuntimeError, PyValueError};

pyo3::import_exception!(motion_bridge.errors, EnvironmentFailed);
pyo3::import_exception!(gymnasium.error, ClosedEnvironmentError);
pyo3::import_exception!(gymnasium.error, ResetNeeded);

/// What Python was doing when the batch returned an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Call {
    /// Building the batch, where a task that cannot be built nearly always has a bad config.
    Make,
    /// Resetting or stepping it.
    Run,
}

/// The Python exception for `error`. No GIL is needed: the exception is only made when raised.
pub(crate) fn to_python(error: &BatchError, call: Call) -> PyErr {
    let text = error.to_string();
    match error {
        BatchError::NoEnvironments
        | BatchError::NoThreads
        | BatchError::TooLarge
        | BatchError::Size { .. }
        | BatchError::Action { .. }
        | BatchError::NoSeed => PyValueError::new_err(text),
        BatchError::Pool(_) => PyRuntimeError::new_err(text),
        // After a failure `reset` builds the environments anew, so these can come from both calls.
        BatchError::Layout(_)
        | BatchError::Physics(_)
        | BatchError::NoRewardTerms
        | BatchError::RewardTermName { .. }
        | BatchError::Mismatch { .. }
        | BatchError::Build { .. } => match call {
            Call::Make => PyValueError::new_err(text),
            Call::Run => EnvironmentFailed::new_err(text),
        },
        BatchError::NotReset => ResetNeeded::new_err(text),
        BatchError::Failed(_) | BatchError::StillFailed(_) => EnvironmentFailed::new_err(text),
    }
}

/// The exception of every call on a batch that is closed.
pub(crate) fn closed() -> PyErr {
    ClosedEnvironmentError::new_err("the batch is closed")
}
