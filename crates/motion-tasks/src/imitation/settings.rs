//! The settings of the imitation task (spec §5.6): read from the factory's JSON or from a whole
//! training config, and checked against the ranges of MP-09.1.

use std::collections::BTreeMap;

use motion_formats::scene::HelperSettings;
use serde::Deserialize;

use super::levels::{self, Level};
use crate::TaskError;
use crate::config::{self, refuse};
use crate::limits::LIMITS;
use crate::ranges::{Range, StepRange};

/// The highest bump of the ground that any level may have, in m.
pub const MAX_GROUND_HEIGHT: f64 = 0.05;

/// The size of a cell of the bumpy ground, in m; the ground is a whole number of cells wide.
pub const CELL: f32 = 0.25;

/// The reward terms by name, and whether the term tracks the clip (and so has a `sigma`).
/// Task 5 makes the terms of the reward the only home of this list.
pub const TERM_NAMES: &[(&str, bool)] = &[
    ("root_position", true),
    ("root_rotation", true),
    ("joint_position", true),
    ("body_rotation", true),
    ("body_velocity", true),
    ("body_angular_velocity", true),
    ("end_effectors", true),
    ("helper_up", false),
    ("helper_side", false),
    ("helper_torque", false),
    ("foot_slide", false),
    ("foot_scrape", false),
    ("action_rate", false),
    ("fall", false),
];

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

/// The settings of the imitation task; every key is required and an unknown key is an error.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The body file, relative to the working folder.
    pub body: String,
    /// The hash of the body file with LF line ends.
    pub body_sha256: String,
    /// The data folder, relative to the working folder.
    pub data: String,
    /// The clip file, relative to the data folder.
    pub clip: String,
    /// The hash of the clip file's bytes.
    pub clip_sha256: String,
    /// The length of an episode in seconds.
    pub episode_seconds: f64,
    /// The side of the ground, in m.
    pub ground_size: f64,
    /// Friction of the ground and the parts.
    pub friction: Range,
    /// Factor on the mass of every part.
    pub mass_scale: Range,
    /// Factor on the strength of every motor axis.
    pub motor_scale: Range,
    /// Control delay in steps.
    pub delay_steps: StepRange,
    /// Time between shoves, in seconds.
    pub shove_interval: Range,
    /// When an episode is lost.
    pub lost: LostLimits,
    /// The helper at full strength, before a level takes some of it away.
    pub helper: HelperSettings,
    /// Weight and width of each reward term, by name.
    pub reward: BTreeMap<String, TermSettings>,
    /// The curriculum levels, from easy to hard.
    pub levels: Vec<Level>,
}

/// The curriculum a factory adds to the settings (plan decision 1).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Curriculum {
    level: usize,
    levels: usize,
}

/// What the bridge gives: the settings and the level to play, from 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The settings, checked.
    pub settings: Settings,
    /// The level to play, from 1 to the number of levels.
    pub level: usize,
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

impl Request {
    /// Reads the JSON text of the factory: the settings and the key `curriculum`. The key is taken
    /// out before the settings are read, so an unknown key of the settings is still named.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the key that is unknown, missing, malformed or out of range,
    /// a `level` that is 0 or above `levels`, or a `levels` that is not the length of the list.
    pub fn from_json(text: &str) -> Result<Self, TaskError> {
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
        let settings: Settings = config::from_value(serde_json::Value::Object(object))?;
        settings.check()?;
        let count = settings.levels.len();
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
        Ok(Self {
            settings,
            level: curriculum.level,
        })
    }
}

/// 64 lower-case hex digits.
fn is_hash(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Refuses a number that is not finite, and one that is not above 0 (`above`) or not 0 or more.
fn number(key: &str, value: f64, above: bool) -> Result<(), TaskError> {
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

impl Settings {
    /// Reads the settings from JSON text and checks them.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the key that is unknown, missing, malformed or out of range.
    pub fn from_json(text: &str) -> Result<Self, TaskError> {
        let settings: Settings = config::from_json(text)?;
        settings.check()?;
        Ok(settings)
    }

    /// Reads `[env.args.settings]` of a whole `config.toml`, and checks it.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the key that is unknown, missing, malformed or out of range.
    pub fn from_training_config(text: &str) -> Result<Self, TaskError> {
        let settings: Settings = config::from_training_config(text)?;
        settings.check()?;
        Ok(settings)
    }

    /// Checks hashes, ranges, ground, helper, reward terms and levels.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the first key that is wrong.
    pub fn check(&self) -> Result<(), TaskError> {
        for (key, hash) in [
            ("body_sha256", &self.body_sha256),
            ("clip_sha256", &self.clip_sha256),
        ] {
            if !is_hash(hash) {
                return Err(refuse(
                    key,
                    format!("`{hash}` is not 64 lower-case hex digits"),
                ));
            }
        }
        self.friction.check("friction", LIMITS.friction)?;
        self.mass_scale.check("mass_scale", LIMITS.mass_scale)?;
        self.motor_scale.check("motor_scale", LIMITS.motor_scale)?;
        self.delay_steps.check("delay_steps", LIMITS.delay_steps)?;
        self.shove_interval
            .check("shove_interval", LIMITS.shove_interval)?;
        number("episode_seconds", self.episode_seconds, true)?;
        self.check_ground()?;
        number("lost.distance", self.lost.distance, true)?;
        number("lost.below", self.lost.below, true)?;
        number("lost.angle", self.lost.angle, true)?;
        self.check_helper()?;
        self.check_reward()?;
        levels::check(&self.levels)
    }

    /// The ground is a whole number of cells wide.
    fn check_ground(&self) -> Result<(), TaskError> {
        number("ground_size", self.ground_size, true)?;
        let cells = self.ground_size / f64::from(CELL);
        if (cells - cells.round()).abs() > 1e-9 * cells.max(1.0) {
            return Err(refuse(
                "ground_size",
                format!(
                    "{} m is not a whole number of cells of {CELL} m",
                    self.ground_size
                ),
            ));
        }
        Ok(())
    }

    /// Every number of the helper is finite and not negative.
    fn check_helper(&self) -> Result<(), TaskError> {
        let h = &self.helper;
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

    /// `reward` names exactly the terms; a `sigma` is there exactly for the tracking terms.
    fn check_reward(&self) -> Result<(), TaskError> {
        for (name, tracking) in TERM_NAMES {
            let key = format!("reward.{name}");
            let Some(term) = self.reward.get(*name) else {
                return Err(refuse(&key, "the term is missing".to_owned()));
            };
            number(&format!("{key}.weight"), term.weight, false)?;
            match (tracking, term.sigma) {
                (true, None) => {
                    return Err(refuse(
                        &format!("{key}.sigma"),
                        "a tracking term needs a sigma".to_owned(),
                    ));
                }
                (true, Some(sigma)) => number(&format!("{key}.sigma"), sigma, true)?,
                (false, Some(_)) => {
                    return Err(refuse(
                        &format!("{key}.sigma"),
                        "only a tracking term has a sigma".to_owned(),
                    ));
                }
                (false, None) => {}
            }
        }
        if let Some(extra) = self
            .reward
            .keys()
            .find(|name| !TERM_NAMES.iter().any(|(known, _)| known == name))
        {
            return Err(refuse(
                &format!("reward.{extra}"),
                "unknown reward term".to_owned(),
            ));
        }
        Ok(())
    }

    /// The length of an episode in steps; `episode_seconds` must be a whole number of steps.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming `episode_seconds`.
    pub fn episode_steps(&self, steps_per_second: u32) -> Result<u32, TaskError> {
        config::episode_steps(self.episode_seconds, steps_per_second)
    }
}
