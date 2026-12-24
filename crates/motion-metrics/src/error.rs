//! The errors of the metrics.

use motion_formats::FormatError;

use crate::broken::BrokenAt;

/// What can go wrong when metrics are computed.
#[derive(Debug, thiserror::Error)]
pub enum MetricsError {
    /// An episode record is not valid or could not be read.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The episode holds a number that cannot be measured.
    #[error("the episode is broken at {at}")]
    Broken {
        /// Where the first such number is.
        at: BrokenAt,
    },
    /// The conditions of a point already have a name that a metric needs for itself.
    #[error("the condition `{name}` is reserved for the part of a value")]
    ReservedCondition {
        /// The name that is taken.
        name: String,
    },
    /// The body has no weight, so a force cannot be a share of it.
    #[error("the body has no weight: the gravity of the world is 0")]
    NoWeight,
    /// A pose of the reference cannot be compared with the body.
    #[error("the reference has a pose in step {step} that does not fit the body")]
    Reference {
        /// The step of the pose.
        step: u32,
    },
}
