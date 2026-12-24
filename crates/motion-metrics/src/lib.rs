//! The metrics of the motion proof of concept: numbers computed from episode records.
//!
//! An [`Episode`] holds a whole episode in memory. [`first_broken`] finds the first step that
//! cannot be measured, [`FallRule`] finds the fall, and [`Measured`] cuts an episode there.
//! [`Totals`] adds up what every metric measures over the episodes of one point and turns the
//! sums into values. Sums and geometry are in `f64`; a value that cannot be computed is left
//! out, never written as 0 or NaN.

mod broken;
mod counts;
mod episode;
mod error;
mod fall;
mod geometry;
mod helper;
mod joint_error;
mod measured;
mod number;
mod sliding;
mod totals;

pub use broken::{BrokenAt, first_broken};
pub use episode::Episode;
pub use error::MetricsError;
pub use fall::FallRule;
pub use joint_error::{PartPose, Reference};
pub use measured::Measured;
pub use totals::{Input, StrikeMode, Totals};
