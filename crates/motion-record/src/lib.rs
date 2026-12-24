//! The recorder interface of the motion proof of concept.
//!
//! Simulation and training call a [`Recorder`] every physics step and know nothing of what is
//! behind it. [`FileRecorder`] writes the episode record of P01, [`Tee`] feeds several recorders,
//! and a viewer implements the trait in its own crate. This crate depends on `motion-formats`
//! only.
//!
//! After the first error of a recorder it is dead: every later call returns
//! [`RecordError::Dead`]. What an error means is the caller's decision.

mod error;
mod file;
mod tee;

pub use error::RecordError;
pub use file::FileRecorder;
pub use tee::Tee;

use motion_formats::episode::{EndReason, Step};

/// Takes the steps of one episode.
pub trait Recorder: Send {
    /// Takes the next step.
    ///
    /// # Errors
    /// [`RecordError`] when the step cannot be recorded; the recorder is dead afterwards.
    fn step(&mut self, step: &Step) -> Result<(), RecordError>;

    /// Ends the episode.
    ///
    /// # Errors
    /// [`RecordError`] when the end cannot be recorded, or [`RecordError::Dead`] when an earlier
    /// call failed.
    fn finish(self: Box<Self>, reason: EndReason) -> Result<(), RecordError>;
}
