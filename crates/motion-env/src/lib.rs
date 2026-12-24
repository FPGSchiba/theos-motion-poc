//! The environments the training bridge steps, and the batch that steps them. The crate does not
//! know Rapier or Python.
//!
//! [`Environment`] is the interface of one environment, [`Batch`] steps many of them in parallel,
//! [`episode_seed`] gives every episode its seed, [`scale_action`] turns a policy's output into the
//! units of a layout and [`conformance`] checks that an environment keeps its promises.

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
