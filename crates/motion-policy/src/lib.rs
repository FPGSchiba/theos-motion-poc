//! Plays the policies that the Python trainer stores, with `tract`.
//!
//! [`Policy::load`] reads a checkpoint folder and refuses it unless it fits the layout and the
//! physics the caller has. [`Policy::act`] turns observations into actions in -1 to 1.

mod error;
mod policy;

pub use error::PolicyError;
pub use policy::{Policy, World};
