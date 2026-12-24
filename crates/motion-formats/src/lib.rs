//! The file formats of the motion proof of concept, and the rules that check them.
//!
//! Every format is one module with its types and a validator. What they share lives here:
//! [`error`] for the errors, [`envelope`] for the `format` and `version` keys, [`text`] for
//! loading and saving RON and JSON, and [`checks`] for the rules every validator uses.

pub mod angles;
pub mod body;
pub mod checks;
pub mod clip;
pub mod envelope;
pub mod error;
pub mod ground;
pub mod scene;
pub mod text;

mod quaternion;

pub use envelope::{Format, FormatName, FormatVersion};
pub use error::{FormatError, Problem};

#[cfg(test)]
mod sample;
