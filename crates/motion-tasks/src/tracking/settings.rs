//! What the settings of every tracking task have in common: their types and their checks.

use serde::Deserialize;

use crate::TaskError;
use crate::config::refuse;

/// When an episode counts as lost: the pelvis is too far from the clip's, too low, or turned too far.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LostLimits {
    /// The distance of the pelvis to the clip's, in m.
    pub distance: f64,
    /// The height of the pelvis below the clip's, in m.
    pub below: f64,
    /// The angle between the two pelvis rotations, in rad.
    pub angle: f64,
}

/// The weight of a reward term, and the width of a tracking term.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TermSettings {
    /// The weight; finite, 0 or more.
    pub weight: f64,
    /// The width of the tracking term, above 0; absent for the other terms.
    pub sigma: Option<f64>,
}

/// Refuses a number that is not finite, and one that is not above 0 (`above`) or not 0 or more.
///
/// # Errors
/// [`TaskError::Settings`] naming `key`.
pub fn number(key: &str, value: f64, above: bool) -> Result<(), TaskError> {
    let good = value.is_finite() && if above { value > 0.0 } else { value >= 0.0 };
    if good {
        return Ok(());
    }
    let what = if above { "above 0" } else { "0 or more" };
    Err(refuse(
        key,
        format!("{value} is not a finite number {what}"),
    ))
}
