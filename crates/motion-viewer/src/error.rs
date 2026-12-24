//! Why a picture cannot be made.

use motion_formats::error::FormatError;
use motion_formats::kinematics::KinematicsError;

/// Why the viewer cannot work with a header or a step.
#[derive(Debug, thiserror::Error)]
pub enum ViewerError {
    /// The header breaks a rule of the format, or its ground does.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The step has a different number of parts or targets than the header's body, or a contact
    /// names a part the body does not have.
    #[error("step {step} does not fit the body of the header")]
    StepDoesNotFit {
        /// The number of the step.
        step: u32,
    },
    /// The parts of the body cannot be placed.
    #[error(transparent)]
    Kinematics(#[from] KinematicsError),
    /// Not everything reached the viewer or the file.
    #[error("the recording was not written completely: {0}")]
    Flush(#[from] rerun::sink::SinkFlushError),
}
