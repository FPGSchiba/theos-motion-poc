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
    /// A striker is the chest or the pelvis itself, so it has no limb and no shoulder.
    #[error("the striker `{part}` is the chest or the pelvis, so it has no limb")]
    StrikerWithoutLimb {
        /// The name of the part.
        part: String,
    },
    /// An attempt names a part that the body does not have or that is no striker.
    #[error("attempts[{attempt}].part: the body has no striker `{part}`")]
    AttemptPart {
        /// The index of the attempt.
        attempt: usize,
        /// The name it gives.
        part: String,
    },
    /// An attempt ends before it starts.
    #[error("attempts[{attempt}].last_step: must not be before first_step")]
    AttemptSteps {
        /// The index of the attempt.
        attempt: usize,
    },
    /// A number of a strike does not fit single precision, such as a momentum change of a limb
    /// that moves at about 1e38 m/s.
    #[error("a number of the strike of `{part}` in step {step} is not finite")]
    StrikeNotFinite {
        /// The name of the striker.
        part: String,
        /// The step of the strike.
        step: u32,
    },
}
