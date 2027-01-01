//! The rules that turn the results files of R1 to R4 into verdicts.
//!
//! [`Sides`] and [`Inputs`] hold the files and check that they belong together. [`table`] lists
//! every measure of the umbrella spec with its limit, and [`judge`] gives the verdicts.
//! [`recordings`] checks that the recordings of the fixed scenes belong to the results, and
//! [`look`] holds what was said about them, and [`report`] gathers all of it into the values of
//! `comparison.json`, from which [`answer`] makes the page for a reader. The crate reads no file
//! and runs no simulation: its caller loads the results and the recordings.

pub mod answer;
mod error;
mod find;
mod inputs;
pub mod look;
mod measures;
pub mod recordings;
pub mod report;

pub use error::CompareError;
pub use inputs::{Inputs, Sides, Source};
pub use measures::{Entry, Judged, Limit, Part, Verdict, judge, table, verdict_of};
