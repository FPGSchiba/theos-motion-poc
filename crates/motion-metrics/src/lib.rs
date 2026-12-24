//! The metrics of the motion proof of concept: numbers computed from episode records.
//!
//! An [`Episode`] holds a whole episode in memory. [`first_broken`] finds the first step that
//! cannot be measured. Sums and geometry are in `f64`; a value that cannot be computed is left
//! out, never written as 0 or NaN.

pub mod broken;
pub mod episode;
pub mod error;

pub use broken::{BrokenAt, first_broken};
pub use episode::Episode;
pub use error::MetricsError;
