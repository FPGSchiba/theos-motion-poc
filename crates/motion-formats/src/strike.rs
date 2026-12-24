//! The strike report format (`*.strikes.json`): what a limb did at the peak of its speed. See
//! `docs/contracts/strikes.md`, which is also the definition P07 builds the detector from.

mod validate;

use serde::{Deserialize, Serialize};

use crate::envelope::{Format, FormatName, FormatVersion};
use crate::error::FormatError;
use crate::text::{self, JsonStyle};

pub use validate::validate;

/// The strikes found in one episode, with the settings that found them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strikes {
    /// Always `"strikes"`.
    pub format: FormatName<Self>,
    /// Always 1.
    pub version: FormatVersion<Self>,
    /// The file name of the episode the strikes are from.
    pub episode: String,
    /// The settings the strikes were found with.
    pub detection: Detection,
    /// The punches that were started, given by the caller; without them the strikes are searched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempts: Option<Vec<Attempt>>,
    /// The strikes, in the order of their steps.
    pub strikes: Vec<Strike>,
}

/// The settings of the detection. They have no default; P07 and P08 choose them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detection {
    /// The least speed of the tip relative to the pelvis that counts, in m/s.
    pub min_speed: f32,
    /// The window of a search, in steps. It looks at the same part only: a step exactly `min_gap`
    /// steps from a strike is inside it, so two strikes of one part found by a search are at least
    /// `min_gap + 1` steps apart. The validator refuses only strikes of one part that are closer
    /// than `min_gap`.
    pub min_gap: u32,
    /// How many steps back the change of momentum looks, 1 or more.
    pub window: u32,
}

/// A punch that was started: the part that throws it and the steps it may peak in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attempt {
    /// The name of the striker part.
    pub part: String,
    /// The first step in which the strike may be.
    pub first_step: u32,
    /// The last step in which the strike may be.
    pub last_step: u32,
}

/// What a limb did at the peak of its speed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strike {
    /// The index of the attempt this is the strike of; set exactly when the report has attempts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u32>,
    /// The name of the striker part.
    pub part: String,
    /// The step of the peak.
    pub step: u32,
    /// The velocity of the tip's centre in the world, in m/s.
    pub velocity: [f32; 3],
    /// The velocity of the tip relative to the pelvis, in the world frame, in m/s.
    pub relative_velocity: [f32; 3],
    /// The momentum of the limb at `step` minus that at `step - window`, in kg·m/s.
    pub momentum_change: [f32; 3],
    /// The unit vector from the shoulder to the tip's centre at `step`, in the world.
    pub direction: [f32; 3],
    /// The upward helper force in that step, at least 0, over the body's weight.
    pub helper_share: f32,
}

impl Format for Strikes {
    const NAME: &'static str = "strikes";
    const VERSION: u32 = 1;
    const TYPE_NAME: &'static str = "Strikes";
}

/// Reads a strike report from JSON text and validates it.
///
/// # Errors
/// A [`FormatError`] for a parse error, a wrong format or version, or a broken rule.
pub fn load(text: &str) -> Result<Strikes, FormatError> {
    let strikes = text::load_json::<Strikes>(text)?;
    validate(&strikes)?;
    Ok(strikes)
}

/// Validates a strike report and writes it as indented JSON.
///
/// # Errors
/// A [`FormatError`] when the report is not valid.
pub fn save(strikes: &Strikes) -> Result<String, FormatError> {
    validate(strikes)?;
    text::save_json(strikes, JsonStyle::Pretty)
}
