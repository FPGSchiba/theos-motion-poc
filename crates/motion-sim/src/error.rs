//! The errors of the simulation.

use motion_formats::FormatError;

/// Why the simulation refused something.
#[derive(Debug, thiserror::Error)]
pub enum SimError {
    /// A body, scene, ground or settings value is invalid.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The settings ask for something this build cannot run; the keys are named.
    #[error("this build cannot run the settings: {}", .keys.join(", "))]
    Settings {
        /// The keys of the settings, such as `rapier_version`.
        keys: Vec<&'static str>,
    },
    /// There is not one state per part of the body.
    #[error("got {found} part states for a body with {expected} parts")]
    StateCount {
        /// The parts of the body.
        expected: usize,
        /// The states given.
        found: usize,
    },
}
