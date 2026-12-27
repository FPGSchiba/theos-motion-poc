//! The rules that turn the results files of R1 to R3 into verdicts.
//!
//! [`Sides`] and [`Inputs`] hold the files and check that they belong together. [`table`] lists
//! every measure of the umbrella spec with its limit, and [`judge`] gives the verdicts. The crate
//! reads no file and runs no simulation: its caller loads the results.

mod error;
mod find;
mod inputs;
mod measures;

pub use error::CompareError;
pub use inputs::{Inputs, Sides, Source};
pub use measures::{Entry, Judged, Limit, Part, Verdict, judge, table, verdict_of};
