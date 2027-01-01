//! The settings of the strike task (P12 spec, §5.6): read from the factory's JSON or from a whole
//! training config, and checked. The keys that the imitation task has too mean the same here.

use std::collections::BTreeMap;

use motion_formats::scene::HelperSettings;
use serde::Deserialize;

use super::schedule::RECOVERY_STEPS;
use crate::TaskError;
use crate::config::{self, refuse};
use crate::limits::LIMITS;
use crate::ranges::{Range, StepRange};
use crate::tracking::reward::{Weighted, checked};
use crate::tracking::settings::{
    LostLimits, TermSettings, factors, ground, hash, helper, lost, number, read_request,
};

/// How many steps before it is due a strike may be told: all whole steps from 110 to 600 ms.
pub const NOTICE: StepRange = StepRange::new(7, 36);

/// The steps from the start, or from the due step of the last strike, to the notice of the next.
pub const PAUSE: StepRange = StepRange::new(75, 150);

/// How far a target may be from the place of the clip's fist, to each side, in m: x sideways, y in
/// height, z along the walk.
pub const BOX: [f64; 3] = [0.30, 0.25, 0.15];

/// What `pause_steps` may be. The next guard is laid over the last punch [`RECOVERY_STEPS`] after its due
/// step and has its full weight 15 steps later; no notice comes before that.
const PAUSE_LIMIT: StepRange = StepRange::new(RECOVERY_STEPS + 15, PAUSE.high);

/// The reward terms of the strike, both tracking terms, in their order after the shared ones.
const TERMS: [&str; 2] = ["strike_position", "strike_speed"];

/// The settings of the strike task; every key is required and an unknown key is an error.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The body file, relative to the working folder.
    pub body: String,
    /// The hash of the body file with LF line ends.
    pub body_sha256: String,
    /// The data folder, relative to the working folder.
    pub data: String,
    /// The file of the walk, relative to the data folder.
    pub clip: String,
    /// The hash of the bytes of the walk's file.
    pub clip_sha256: String,
    /// The file of the punch, relative to the data folder.
    pub punch: String,
    /// The hash of the bytes of the punch's file.
    pub punch_sha256: String,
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
    /// When an episode is lost.
    pub lost: LostLimits,
    /// The helper at full strength, before a level takes some of it away.
    pub helper: HelperSettings,
    /// Weight and width of each reward term, by name: the shared ones and those of the strike.
    pub reward: BTreeMap<String, TermSettings>,
    /// The strikes of an episode.
    pub strike: StrikeSettings,
    /// The curriculum levels, from easy to hard.
    pub levels: Vec<Level>,
}

/// What strikes, when and where.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrikeSettings {
    /// The part that strikes; it has the role `Striker`.
    pub part: String,
    /// The end of the guard in the punch, in 1/60 s of the clip: it is held there until the punch.
    pub hold_frame: u32,
    /// Where the fist is fastest in the punch, in 1/60 s of the clip.
    pub peak_frame: u32,
    /// How many steps before it is due a strike is told; a part of [`NOTICE`].
    pub notice_steps: StepRange,
    /// The steps from the start, or from the due step of the last strike, to the next notice.
    pub pause_steps: StepRange,
    /// How far a target may be from the place of the clip's fist, to each side, in m; at most [`BOX`].
    pub r#box: [f64; 3],
}

/// What one level of the curriculum plays.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    /// The share of the helper's limits that is left, from 1 down to 0.
    pub helper_factor: f64,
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

    /// Checks hashes, ranges, ground, helper, reward terms, strike and levels.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the first key that is wrong.
    pub fn check(&self) -> Result<(), TaskError> {
        hash("body_sha256", &self.body_sha256)?;
        hash("clip_sha256", &self.clip_sha256)?;
        hash("punch_sha256", &self.punch_sha256)?;
        self.friction.check("friction", LIMITS.friction)?;
        self.mass_scale.check("mass_scale", LIMITS.mass_scale)?;
        self.motor_scale.check("motor_scale", LIMITS.motor_scale)?;
        self.delay_steps.check("delay_steps", LIMITS.delay_steps)?;
        number("episode_seconds", self.episode_seconds, true)?;
        ground(self.ground_size)?;
        lost(&self.lost)?;
        helper(&self.helper)?;
        self.weights()?;
        self.strike.check()?;
        let helper: Vec<f64> = self
            .levels
            .iter()
            .map(|level| level.helper_factor)
            .collect();
        factors(&helper)
    }

    /// The weights and widths of the shared reward terms, and those of `strike_position` and
    /// `strike_speed`. `reward` names exactly these terms.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the first key of `reward` that is wrong.
    pub(crate) fn weights(&self) -> Result<(Weighted, [(f64, f64); 2]), TaskError> {
        let mut shared = self.reward.clone();
        shared.retain(|name, _| !TERMS.contains(&name.as_str()));
        let [position, speed] = TERMS.map(|name| checked(&self.reward, name, true));
        Ok((Weighted::of(&shared)?, [position?, speed?]))
    }

    /// The length of an episode in steps; `episode_seconds` must be a whole number of steps.
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming `episode_seconds`.
    pub fn episode_steps(&self, steps_per_second: u32) -> Result<u32, TaskError> {
        config::episode_steps(self.episode_seconds, steps_per_second)
    }
}

impl StrikeSettings {
    /// Checks the two frames, the two ranges and the box. The part and the length of the punch are
    /// checked with the files.
    fn check(&self) -> Result<(), TaskError> {
        if self.peak_frame <= self.hold_frame {
            return Err(refuse(
                "strike.peak_frame",
                format!(
                    "{} is not after `hold_frame`, which is {}",
                    self.peak_frame, self.hold_frame
                ),
            ));
        }
        self.notice_steps.check("strike.notice_steps", NOTICE)?;
        self.pause_steps.check("strike.pause_steps", PAUSE_LIMIT)?;
        let lead = self.peak_frame - self.hold_frame;
        if lead >= self.notice_steps.low {
            return Err(refuse(
                "strike.peak_frame",
                format!(
                    "{} is {lead} frames after `hold_frame`; the clip would move before a strike is \
                     told, {} steps before it is due",
                    self.peak_frame, self.notice_steps.low
                ),
            ));
        }
        for (side, most) in self.r#box.into_iter().zip(BOX) {
            // Not a number is in no range.
            if !(0.0..=most).contains(&side) {
                return Err(refuse(
                    "strike.box",
                    format!("{side} m is not from 0 to {most} m"),
                ));
            }
        }
        Ok(())
    }
}
