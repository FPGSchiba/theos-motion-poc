//! The metrics of the motion proof of concept: numbers computed from episode records.
//!
//! An [`Episode`] holds a whole episode in memory. [`first_broken`] finds the first step that
//! cannot be measured, by the rule of [`is_broken`], [`FallRule`] finds the fall, and [`Measured`]
//! cuts an episode there.
//! [`Totals`] adds up what every metric measures over the episodes of one point and turns the
//! sums into values. [`report`] finds the strikes of one episode. [`measure`] does all of this
//! for scenes and episodes in files. Sums and geometry are in `f64`; a value that cannot be
//! computed is left out, never written as 0 or NaN.

mod aim;
mod broken;
mod counts;
mod episode;
mod error;
mod fall;
mod geometry;
mod helper;
mod joint_error;
mod limb_speed;
pub mod measure;
mod measured;
mod number;
mod scene_names;
mod sliding;
mod stats;
mod strikes;
mod totals;

pub use aim::{Aim, Aimed, aim_counts, aim_measures};
pub use broken::{BrokenAt, first_broken, is_broken};
pub use episode::Episode;
pub use error::MetricsError;
pub use fall::FallRule;
pub use helper::{helper_shares, weight_of};
pub use joint_error::{JointPlaces, PartPose, Reference};
pub use measured::Measured;
pub use scene_names::{SceneNameError, check_scene_names};
pub use sliding::{step_slide, touches_ground};
pub use strikes::{DETECTION, check_strikers, is_striker, report};
pub use totals::{Input, StrikeMode, Totals};
