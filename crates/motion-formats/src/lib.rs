//! The file formats of the motion proof of concept, and the rules that check them.
//!
//! Every format is one module with its types and a validator. What they share lives here:
//! [`error`] for the errors and [`envelope`] for the `format` and `version` keys. Loading and
//! saving RON and JSON (`text`) and the rules every validator uses (`checks`) are private to the
//! crate. [`physics`] and [`conditions`] are parts that more than one format holds. [`angles`] and
//! [`kinematics`] are the maths every phase shares.

pub mod angles;
pub mod body;
mod checks;
pub mod clip;
pub mod conditions;
pub mod envelope;
pub mod episode;
pub mod error;
pub mod ground;
pub mod kinematics;
pub mod layout;
pub mod physics;
pub mod results;
pub mod scene;
pub mod strike;
mod text;

mod quaternion;

pub use envelope::{Format, FormatName, FormatVersion};
pub use error::{FormatError, Problem};

#[cfg(test)]
mod sample;
