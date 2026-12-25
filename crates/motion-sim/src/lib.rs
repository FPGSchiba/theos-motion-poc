//! The physics of the motion proof of concept: dolls built from a body file, in a world with
//! Rapier (contract `body`, phase P02).
//!
//! [`World`] holds one body in one scene; its caller steps it with [`Controls`] and gets every
//! step as a record of the episode contract. The modules below it are its parts.

pub mod bench;
pub mod contacts;
pub mod controls;
pub(crate) mod convert;
pub mod doll;
pub mod error;
pub mod ground;
pub mod run;
pub mod settings;
mod start;
pub mod world;

pub use controls::{Controls, NO_HELPER, Push};
pub use error::SimError;
pub use world::World;
