//! The settings of the standing task (spec §5.6): read from the factory's JSON or from a whole
//! training config, and checked against the ranges of MP-09.1.

use serde::Deserialize;

use crate::TaskError;
use crate::ranges::{Range, StepRange};

/// The ranges of MP-09.1: a range of the settings may be narrower than its limit, never wider.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Friction of the ground and the parts.
    pub friction: Range,
    /// Factor on the mass of every part.
    pub mass_scale: Range,
    /// Factor on the strength of every motor axis.
    pub motor_scale: Range,
    /// Control delay in steps (0 to 33 ms at 60 Hz).
    pub delay_steps: StepRange,
    /// Speed given to the shoved part, in m/s.
    pub shove_speed: Range,
    /// Time between shoves, in seconds.
    pub shove_interval: Range,
}

/// The limits of MP-09.1.
pub const LIMITS: Limits = Limits {
    friction: Range::new(0.4, 1.2),
    mass_scale: Range::new(0.85, 1.15),
    motor_scale: Range::new(0.85, 1.15),
    delay_steps: StepRange::new(0, 2),
    shove_speed: Range::new(0.3, 1.5),
    shove_interval: Range::new(3.0, 8.0),
};

/// The weights of the reward terms (spec §5.5). Each is finite and not negative.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weights {
    /// Reward for being alive in a step.
    pub alive: f64,
    /// Weight of the chest's tilt from vertical.
    pub upright: f64,
    /// Weight of the pelvis height's distance from its rest height.
    pub height: f64,
    /// Weight of the pelvis's horizontal speed.
    pub still: f64,
    /// Weight of the squared joint angles.
    pub pose: f64,
    /// Weight of the change of the targets between steps.
    pub action_rate: f64,
    /// Weight of the penalty in the step that terminates the episode.
    pub fall: f64,
}

impl Weights {
    fn named(&self) -> [(&'static str, f64); 7] {
        [
            ("reward.alive", self.alive),
            ("reward.upright", self.upright),
            ("reward.height", self.height),
            ("reward.still", self.still),
            ("reward.pose", self.pose),
            ("reward.action_rate", self.action_rate),
            ("reward.fall", self.fall),
        ]
    }
}

/// The settings of the standing task; every key is required and an unknown key is an error.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The body file, relative to the working folder.
    pub body: String,
    /// The length of an episode in seconds.
    pub episode_seconds: f64,
    /// Friction of the ground and the parts.
    pub friction: Range,
    /// Factor on the mass of every part.
    pub mass_scale: Range,
    /// Factor on the strength of every motor axis.
    pub motor_scale: Range,
    /// Control delay in steps.
    pub delay_steps: StepRange,
    /// Speed given to the shoved part, in m/s.
    pub shove_speed: Range,
    /// Time between shoves, in seconds.
    pub shove_interval: Range,
    /// The weights of the reward terms.
    pub reward: Weights,
}

/// The settings inside a whole training config: `[env.args.settings]`.
#[derive(Deserialize)]
struct Config {
    env: ConfigEnv,
}

#[derive(Deserialize)]
struct ConfigEnv {
    args: ConfigArgs,
}

#[derive(Deserialize)]
struct ConfigArgs {
    settings: Settings,
}

/// The name between the backticks after `marker` in `text`, such as the field of
/// "missing field `fall`".
fn field_after(text: &str, marker: &str) -> Option<String> {
    let rest = &text[text.find(marker)? + marker.len()..];
    rest.find('`').map(|end| rest[..end].to_owned())
}

/// A settings error whose key is the full dotted path, also for a missing field, which
/// `serde_path_to_error` reports at its parent.
fn path_error(
    error: &serde_path_to_error::Error<impl std::fmt::Display>,
    prefix: &str,
) -> TaskError {
    let path = error.path().to_string();
    let mut key = path
        .strip_prefix(prefix)
        .unwrap_or(&path)
        .trim_start_matches('.')
        .to_owned();
    let message = error.inner().to_string();
    // An unknown field is already the last step of the path; a missing one is not.
    if let Some(field) = field_after(&message, "missing field `") {
        if !key.is_empty() {
            key.push('.');
        }
        key.push_str(&field);
    }
    TaskError::Settings { key, message }
}

impl Settings {
    /// Reads the settings from the JSON text the factory gets, and checks them.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the key that is unknown, missing, malformed or out of range.
    pub fn from_json(text: &str) -> Result<Self, TaskError> {
        let mut json = serde_json::Deserializer::from_str(text);
        let settings: Settings =
            serde_path_to_error::deserialize(&mut json).map_err(|e| path_error(&e, ""))?;
        settings.check()?;
        Ok(settings)
    }

    /// Reads `[env.args.settings]` of a whole `config.toml`, and checks it.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the key that is unknown, missing, malformed or out of range.
    pub fn from_training_config(text: &str) -> Result<Self, TaskError> {
        let syntax = |e: toml::de::Error| TaskError::Settings {
            key: String::new(),
            message: e.to_string(),
        };
        let toml = toml::de::Deserializer::parse(text).map_err(syntax)?;
        let config: Config = serde_path_to_error::deserialize(toml)
            .map_err(|e| path_error(&e, "env.args.settings"))?;
        let settings = config.env.args.settings;
        settings.check()?;
        Ok(settings)
    }

    /// Checks every range against [`LIMITS`], the episode length and the weights.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the first key that is wrong.
    pub fn check(&self) -> Result<(), TaskError> {
        self.friction.check("friction", LIMITS.friction)?;
        self.mass_scale.check("mass_scale", LIMITS.mass_scale)?;
        self.motor_scale.check("motor_scale", LIMITS.motor_scale)?;
        self.delay_steps.check("delay_steps", LIMITS.delay_steps)?;
        self.shove_speed.check("shove_speed", LIMITS.shove_speed)?;
        self.shove_interval
            .check("shove_interval", LIMITS.shove_interval)?;
        if !(self.episode_seconds.is_finite() && self.episode_seconds > 0.0) {
            return Err(TaskError::Settings {
                key: "episode_seconds".to_owned(),
                message: format!("{} is not a finite number above 0", self.episode_seconds),
            });
        }
        for (key, weight) in self.reward.named() {
            if !(weight.is_finite() && weight >= 0.0) {
                return Err(TaskError::Settings {
                    key: key.to_owned(),
                    message: format!("{weight} is not a finite number, 0 or more"),
                });
            }
        }
        Ok(())
    }

    /// The length of an episode in steps; `episode_seconds` must be a whole number of steps.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming `episode_seconds`.
    pub fn episode_steps(&self, steps_per_second: u32) -> Result<u32, TaskError> {
        let exact = self.episode_seconds * f64::from(steps_per_second);
        let steps = exact.round();
        let whole = (exact - steps).abs() < 1e-6 * steps.max(1.0);
        if !whole || steps < 1.0 || steps > f64::from(u32::MAX) {
            return Err(TaskError::Settings {
                key: "episode_seconds".to_owned(),
                message: format!(
                    "{} s is not a whole number of steps at {steps_per_second} steps per second",
                    self.episode_seconds
                ),
            });
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "checked to be whole and within u32 above"
        )]
        Ok(steps as u32)
    }
}
