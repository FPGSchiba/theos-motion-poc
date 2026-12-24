//! The environments the training bridge steps: Rapier worlds behind one interface.
//!
//! [`Environment`] is the interface, [`episode_seed`] gives every episode its seed and
//! [`scale_action`] turns a policy's output into the units of a layout.

mod action;
mod batch;
pub mod conformance;
mod environment;
mod error;
mod seed;
mod shape;
mod slot;

pub use action::{ScaleError, scale_action};
pub use batch::{Batch, StepOutput, default_threads};
pub use environment::{EnvError, Environment, Factory, Outcome};
pub use error::{BatchError, Cause, Failure};
pub use seed::episode_seed;
