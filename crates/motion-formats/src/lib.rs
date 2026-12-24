//! The file formats of the motion proof of concept, and the rules that check them.
//!
//! Every format is one module with its types and a validator. What they share lives here:
//! [`error`] for the errors, [`envelope`] for the `format` and `version` keys, [`text`] for
//! loading and saving RON and JSON, and [`checks`] for the rules every validator uses.
//! [`physics`] and [`conditions`] are parts that more than one format holds.

pub mod angles;
pub mod body;
pub mod checks;
pub mod clip;
pub mod conditions;
pub mod envelope;
pub mod episode;
pub mod error;
pub mod ground;
pub mod layout;
pub mod physics;
pub mod results;
pub mod scene;
pub mod strike;
pub mod text;

mod quaternion;

pub use envelope::{Format, FormatName, FormatVersion};
pub use error::{FormatError, Problem};

#[cfg(test)]
mod sample;
