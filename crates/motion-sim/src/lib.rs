//! The physics of the motion proof of concept: dolls built from a body file, in a world with
//! Rapier (contract `body`, phase P02).
//!
//! The crate holds the errors, the physics settings, the ground, the doll and its contacts so far;
//! the world follows in the same phase.

pub mod contacts;
pub(crate) mod convert;
pub mod doll;
pub mod error;
pub mod ground;
pub mod settings;

pub use error::SimError;
