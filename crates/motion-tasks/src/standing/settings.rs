//! The settings of the standing task (spec §5.6): read from the factory's JSON or from a whole
//! training config, and checked against the ranges of MP-09.1.

use serde::Deserialize;

use crate::TaskError;
use crate::config::{self, refuse};
use crate::ranges::{Range, StepRange};

pub use crate::limits::{LIMITS, Limits};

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

impl Settings {
    /// Reads the settings from the JSON text the factory gets, and checks them.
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
            return Err(refuse(
                "episode_seconds",
                format!("{} is not a finite number above 0", self.episode_seconds),
            ));
        }
        for (key, weight) in self.reward.named() {
            if !(weight.is_finite() && weight >= 0.0) {
                return Err(refuse(
                    key,
                    format!("{weight} is not a finite number, 0 or more"),
                ));
            }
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
