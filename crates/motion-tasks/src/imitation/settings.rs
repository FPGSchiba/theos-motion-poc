//! The settings of the imitation task (spec §5.6): read from the factory's JSON or from a whole
//! training config, and checked against the ranges of MP-09.1.

use std::collections::BTreeMap;

use motion_formats::scene::HelperSettings;
use serde::Deserialize;

use super::levels::{self, Level};
use crate::TaskError;
use crate::config;
use crate::limits::LIMITS;
use crate::ranges::{Range, StepRange};
use crate::tracking::reward::Weighted;
use crate::tracking::settings::{ground, hash, helper, lost, number, read_request};

pub use crate::tracking::settings::{CELL, LostLimits, TermSettings};

/// The highest bump of the ground that any level may have, in m.
pub const MAX_GROUND_HEIGHT: f64 = 0.05;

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

/// What the bridge gives: the settings and the level to play, from 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The settings, checked.
    pub settings: Settings,
    /// The level to play, from 1 to the number of levels.
    pub level: usize,
}

impl Request {
    /// Reads the JSON text of the factory: the settings and the key `curriculum`.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the key that is unknown, missing, malformed or out of range,
    /// a `level` that is 0 or above `levels`, or a `levels` that is not the length of the list.
    pub fn from_json(text: &str) -> Result<Self, TaskError> {
        let (settings, level) = read_request(text, |settings: &Settings| {
            settings.check()?;
            Ok(settings.levels.len())
        })?;
        Ok(Self { settings, level })
    }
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
        hash("body_sha256", &self.body_sha256)?;
        hash("clip_sha256", &self.clip_sha256)?;
        self.friction.check("friction", LIMITS.friction)?;
        self.mass_scale.check("mass_scale", LIMITS.mass_scale)?;
        self.motor_scale.check("motor_scale", LIMITS.motor_scale)?;
        self.delay_steps.check("delay_steps", LIMITS.delay_steps)?;
        self.shove_interval
            .check("shove_interval", LIMITS.shove_interval)?;
        number("episode_seconds", self.episode_seconds, true)?;
        ground(self.ground_size)?;
        lost(&self.lost)?;
        helper(&self.helper)?;
        self.check_reward()?;
        levels::check(&self.levels)
    }

    /// `reward` names exactly the terms of the reward, with a `sigma` for the tracking ones.
    fn check_reward(&self) -> Result<(), TaskError> {
        Weighted::of(&self.reward).map(drop)
    }

    /// The length of an episode in steps; `episode_seconds` must be a whole number of steps.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming `episode_seconds`.
    pub fn episode_steps(&self, steps_per_second: u32) -> Result<u32, TaskError> {
        config::episode_steps(self.episode_seconds, steps_per_second)
    }
}
