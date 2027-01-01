//! What the settings of every tracking task have in common: their types and their checks.

use motion_clips::ClipSampler;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::HelperSettings;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::reference::centred;
use crate::TaskError;
use crate::config::{self, refuse};
use crate::numbers::narrow;

/// The size of a cell of the bumpy ground, in m; the ground is a whole number of cells wide.
pub const CELL: f32 = 0.25;

/// The ground the clip's path must leave free on every side, in m.
const PATH_MARGIN: f64 = 4.0;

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
pub(crate) fn number(key: &str, value: f64, above: bool) -> Result<(), TaskError> {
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

/// Refuses a hash that is not 64 lower-case hex digits.
///
/// # Errors
/// [`TaskError::Settings`] naming `key`.
pub(crate) fn hash(key: &str, text: &str) -> Result<(), TaskError> {
    let digit = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if text.len() == 64 && text.bytes().all(digit) {
        return Ok(());
    }
    Err(refuse(
        key,
        format!("`{text}` is not 64 lower-case hex digits"),
    ))
}

/// Every limit of `lost` is above 0.
///
/// # Errors
/// [`TaskError::Settings`] naming the first key that is wrong.
pub(crate) fn lost(limits: &LostLimits) -> Result<(), TaskError> {
    number("lost.distance", limits.distance, true)?;
    number("lost.below", limits.below, true)?;
    number("lost.angle", limits.angle, true)
}

/// Every number of `helper` is finite and not negative.
///
/// # Errors
/// [`TaskError::Settings`] naming the first key that is wrong.
pub(crate) fn helper(h: &HelperSettings) -> Result<(), TaskError> {
    let named = [
        ("hip_height", h.hip_height),
        ("stiffness", h.stiffness),
        ("damping", h.damping),
        ("side_stiffness", h.side_stiffness),
        ("side_damping", h.side_damping),
        ("upright_stiffness", h.upright_stiffness),
        ("upright_damping", h.upright_damping),
        ("max_up_force", h.max_up_force),
        ("max_side_force", h.max_side_force),
        ("max_upright_torque", h.max_upright_torque),
    ];
    for (name, value) in named {
        number(&format!("helper.{name}"), f64::from(value), false)?;
    }
    Ok(())
}

/// The ground is a whole number of cells of [`CELL`] wide.
///
/// # Errors
/// [`TaskError::Settings`] naming `ground_size`.
pub(crate) fn ground(size: f64) -> Result<(), TaskError> {
    number("ground_size", size, true)?;
    let cells = size / f64::from(CELL);
    if (cells - cells.round()).abs() > 1e-9 * cells.max(1.0) {
        return Err(refuse(
            "ground_size",
            format!("{size} m is not a whole number of cells of {CELL} m"),
        ));
    }
    Ok(())
}

/// Refuses a ground on which the path of `steps` steps from the clip's start comes closer than 4 m to
/// an edge.
///
/// # Errors
/// [`TaskError::Settings`] naming `ground_size`.
pub(crate) fn path(
    ground_size: f64,
    sampler: &ClipSampler,
    steps: u32,
    step_seconds: f64,
) -> Result<(), TaskError> {
    let [x, z] = centred(sampler, 0.0, f64::from(steps) * step_seconds).map(f64::from);
    let first = sampler.sample_held_exact(0.0).root.position;
    let furthest = (0..=steps)
        .map(|step| {
            let moved = sampler
                .sample_held_exact(f64::from(step) * step_seconds)
                .root
                .position
                - first;
            (x + moved.x).abs().max((z + moved.z).abs())
        })
        .fold(0.0, f64::max);
    let room = ground_size / 2.0 - PATH_MARGIN;
    if furthest <= room {
        return Ok(());
    }
    Err(refuse(
        "ground_size",
        format!(
            "the clip's path goes {furthest:.2} m from the middle; a ground of {ground_size} m has \
             room for {room:.2} m with {PATH_MARGIN} m to spare"
        ),
    ))
}

/// The length of a step of `physics`, in s.
pub(crate) fn step_seconds(physics: &PhysicsSettings) -> f64 {
    1.0 / f64::from(physics.steps_per_second)
}

/// The clip an episode begins with is cyclic.
///
/// # Errors
/// [`TaskError::Settings`] naming `clip`.
pub(crate) fn cyclic(sampler: &ClipSampler) -> Result<(), TaskError> {
    if sampler.is_cyclic() {
        return Ok(());
    }
    Err(refuse(
        "clip",
        "the clip is not cyclic; an episode begins anywhere in its cycle".to_owned(),
    ))
}

/// The entry of `level`, from 1, in the list `levels`.
///
/// # Errors
/// [`TaskError::Settings`] naming `curriculum.level` for a level that is not in the list.
pub(crate) fn level_of<L: Copy>(levels: &[L], level: usize) -> Result<L, TaskError> {
    let found = level.checked_sub(1).and_then(|at| levels.get(at));
    found.copied().ok_or_else(|| {
        let count = levels.len();
        refuse(
            "curriculum.level",
            format!("{level} is not a level from 1 to {count}"),
        )
    })
}

/// The `helper_factor` of every level: from 0 to 1, starting at 1 and never rising.
///
/// # Errors
/// [`TaskError::Settings`] naming `levels` for a list without a level, else the first
/// `helper_factor` that is wrong.
pub(crate) fn factors(levels: &[f64]) -> Result<(), TaskError> {
    let wrong =
        |place: usize, message| Err(refuse(&format!("levels[{place}].helper_factor"), message));
    let Some(first) = levels.first() else {
        return Err(refuse("levels", "the list has no level".to_owned()));
    };
    for (place, factor) in levels.iter().enumerate() {
        if !(0.0..=1.0).contains(factor) {
            return wrong(place, format!("{factor} is not a number from 0 to 1"));
        }
    }
    if (first - 1.0).abs() > f64::EPSILON {
        return wrong(0, format!("the first level has factor {first}, not 1"));
    }
    for (place, pair) in levels.windows(2).enumerate() {
        let (before, now) = (pair[0], pair[1]);
        if now > before {
            return wrong(
                place + 1,
                format!("the factor rises from {before} to {now}"),
            );
        }
    }
    Ok(())
}

/// The helper of a level: `full` with its three limits times `factor`; `None` at factor 0. The
/// springs stay as they are.
pub(crate) fn scaled(full: &HelperSettings, factor: f64) -> Option<HelperSettings> {
    if factor <= 0.0 {
        return None;
    }
    let factor = narrow(factor);
    Some(HelperSettings {
        max_up_force: full.max_up_force * factor,
        max_side_force: full.max_side_force * factor,
        max_upright_torque: full.max_upright_torque * factor,
        ..*full
    })
}

/// The curriculum a factory adds to the settings.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Curriculum {
    level: usize,
    levels: usize,
}

/// `error` with `prefix` before the key it names.
fn under(prefix: &str, error: TaskError) -> TaskError {
    match error {
        TaskError::Settings { key, message } => TaskError::Settings {
            key: format!("{prefix}.{key}"),
            message,
        },
        other => other,
    }
}

/// Reads the JSON text of a factory: the settings and the level to play, from 1. The key
/// `curriculum` is taken out before the settings are read, so an unknown key of the settings is still
/// named. `levels` checks the settings and gives the number of their levels.
///
/// # Errors
/// [`TaskError::Settings`] naming the key that is unknown, missing or malformed, a `level` that is 0
/// or above `levels`, or a `levels` that is not the number of levels; and those of `levels`.
pub(crate) fn read_request<S: DeserializeOwned>(
    text: &str,
    levels: impl Fn(&S) -> Result<usize, TaskError>,
) -> Result<(S, usize), TaskError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| refuse("", e.to_string()))?;
    let serde_json::Value::Object(mut object) = value else {
        return Err(refuse("", "the settings are not an object".to_owned()));
    };
    let curriculum = object.remove("curriculum").ok_or_else(|| {
        refuse(
            "curriculum",
            "missing; the level to play is needed".to_owned(),
        )
    })?;
    let curriculum: Curriculum =
        config::from_value(curriculum).map_err(|e| under("curriculum", e))?;
    let settings: S = config::from_value(serde_json::Value::Object(object))?;
    let count = levels(&settings)?;
    if curriculum.levels != count {
        return Err(refuse(
            "curriculum.levels",
            format!(
                "{} levels asked for, the list has {count}",
                curriculum.levels
            ),
        ));
    }
    if !(1..=count).contains(&curriculum.level) {
        return Err(refuse(
            "curriculum.level",
            format!("{} is not a level from 1 to {count}", curriculum.level),
        ));
    }
    Ok((settings, curriculum.level))
}
