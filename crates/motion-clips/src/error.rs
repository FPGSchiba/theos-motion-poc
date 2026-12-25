//! The error of the clip crate.

use motion_formats::FormatError;
use motion_formats::kinematics::KinematicsError;

/// Why a clip could not be sampled or placed.
#[derive(Debug, thiserror::Error)]
pub enum ClipError {
    /// The clip or the body is not valid, or the clip does not fit the body.
    #[error("the clip or the body cannot be used: {0}")]
    Format(#[from] FormatError),
    /// A scene names no clip where one is needed.
    #[error("no clip to play")]
    NoClip,
    /// A scene starts at a time at or past the end of a clip that is not cyclic.
    #[error("the start {from} s is at or past the end of the clip, which lasts {duration} s")]
    StartsPastEnd {
        /// The start time asked for, in s.
        from: f64,
        /// The duration of the clip, in s.
        duration: f64,
    },
    /// A rate that is not a positive, finite number.
    #[error("the rate is not a positive, finite number")]
    Rate,
    /// The parts of the body could not be placed.
    #[error("the parts cannot be placed: {0}")]
    Kinematics(#[from] KinematicsError),
}
