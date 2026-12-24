//! The physics of the motion proof of concept: dolls built from a body file, in a world with
//! Rapier (contract `body`, phase P02).
//!
//! The crate holds the errors, the physics settings and the ground so far; the doll and the world follow in
//! the same phase.

pub(crate) mod convert;
pub mod error;
pub mod ground;
pub mod settings;

pub use error::SimError;
