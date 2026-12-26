//! The tasks of the proof of concept: environments a policy is trained on, and the parts they share.
//!
//! A shared part (such as [`ranges`]) knows nothing of any task; a task is one module (such as
//! [`standing`]).

pub mod delay;
mod error;
pub mod observe;
mod quat;
pub mod randomise;
pub mod ranges;
pub mod shoves;
pub mod standing;

pub use error::TaskError;
pub use ranges::{Range, StepRange};
