//! The environments the training bridge steps: Rapier worlds behind one interface.
//!
//! [`Environment`] is the interface, [`episode_seed`] gives every episode its seed and
//! [`scale_action`] turns a policy's output into the units of a layout.

mod action;
mod environment;
mod seed;

pub use action::{ScaleError, scale_action};
pub use environment::{EnvError, Environment, Factory, Outcome};
pub use seed::episode_seed;
