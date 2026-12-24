//! The physics of the motion proof of concept: dolls built from a body file, in a world with
//! Rapier (contract `body`, phase P02).
//!
//! The crate holds the errors and the physics settings so far; the doll and the world follow in
//! the same phase.

pub mod error;
pub mod settings;

pub use error::SimError;
