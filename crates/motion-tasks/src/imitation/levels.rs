//! The curriculum levels of spec §5.6: ground, shoves and help, from easy to hard.

use motion_formats::scene::HelperSettings;
use serde::Deserialize;

use super::settings::MAX_GROUND_HEIGHT;
use crate::TaskError;
use crate::config::refuse;
use crate::limits::LIMITS;
use crate::ranges::Range;

/// What one level of the curriculum plays.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    /// The height of the bumps of the ground, in m.
    pub ground_height: Range,
    /// The speed of a shove, in m/s; the key is left out for a level without shoves.
    pub shove_speed: Option<Range>,
    /// The share of the helper's limits that is left, from 1 down to 0.
    pub helper_factor: f64,
}

/// An `f64` factor as the `f32` of a scene file.
#[expect(
    clippy::cast_possible_truncation,
    reason = "f32 is the precision of a scene file; the factor is between 0 and 1"
)]
fn narrow(x: f64) -> f32 {
    x as f32
}

impl Level {
    /// The helper of this level: `full` with its three limits times the factor; `None` at factor 0.
    /// The springs stay as they are.
    #[must_use]
    pub fn helper(&self, full: &HelperSettings) -> Option<HelperSettings> {
        if self.helper_factor <= 0.0 {
            return None;
        }
        let factor = narrow(self.helper_factor);
        Some(HelperSettings {
            max_up_force: full.max_up_force * factor,
            max_side_force: full.max_side_force * factor,
            max_upright_torque: full.max_upright_torque * factor,
            ..*full
        })
    }

    /// The fastest shove of the level; 0 for a level without shoves.
    fn fastest_shove(&self) -> f64 {
        self.shove_speed.map_or(0.0, |range| range.high)
    }
}

/// Checks the list of levels against the rules of §5.6.
///
/// # Errors
/// [`TaskError::Settings`] naming the first key that is wrong.
pub fn check(levels: &[Level]) -> Result<(), TaskError> {
    if levels.is_empty() {
        return Err(refuse("levels", "the list has no level".to_owned()));
    }
    let ground = Range::new(0.0, MAX_GROUND_HEIGHT);
    for (place, level) in levels.iter().enumerate() {
        let at = |key: &str| format!("levels[{place}].{key}");
        level.ground_height.check(&at("ground_height"), ground)?;
        if let Some(speed) = level.shove_speed {
            speed.check(&at("shove_speed"), LIMITS.shove_speed)?;
        }
        let factor = level.helper_factor;
        if !(factor.is_finite() && (0.0..=1.0).contains(&factor)) {
            return Err(refuse(
                &at("helper_factor"),
                format!("{factor} is not a number from 0 to 1"),
            ));
        }
    }
    check_order(levels)
}

/// Along the list the highest ground and the fastest shove never fall and the factor never rises,
/// starting at 1.
fn check_order(levels: &[Level]) -> Result<(), TaskError> {
    if (levels[0].helper_factor - 1.0).abs() > f64::EPSILON {
        return Err(refuse(
            "levels[0].helper_factor",
            format!(
                "the first level has factor {}, not 1",
                levels[0].helper_factor
            ),
        ));
    }
    for (place, pair) in levels.windows(2).enumerate() {
        let (before, now) = (&pair[0], &pair[1]);
        let at = |key: &str| format!("levels[{}].{key}", place + 1);
        if now.ground_height.high < before.ground_height.high {
            return Err(refuse(
                &at("ground_height"),
                format!(
                    "the highest ground falls from {} to {}",
                    before.ground_height.high, now.ground_height.high
                ),
            ));
        }
        if now.fastest_shove() < before.fastest_shove() {
            return Err(refuse(
                &at("shove_speed"),
                format!(
                    "the fastest shove falls from {} to {} (a level without shoves counts as 0)",
                    before.fastest_shove(),
                    now.fastest_shove()
                ),
            ));
        }
        if now.helper_factor > before.helper_factor {
            return Err(refuse(
                &at("helper_factor"),
                format!(
                    "the factor rises from {} to {}",
                    before.helper_factor, now.helper_factor
                ),
            ));
        }
    }
    Ok(())
}
