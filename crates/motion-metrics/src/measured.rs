//! The measured steps of an episode (spec §5.2): those before the fall.

use motion_formats::episode::{EndReason, Header, Step};

use crate::broken::first_broken;
use crate::episode::Episode;
use crate::error::MetricsError;
use crate::fall::FallRule;

/// An episode that is not broken, cut at its fall: every metric reads only these steps.
#[derive(Debug, Clone, Copy)]
pub struct Measured<'a> {
    episode: &'a Episode,
    /// How many steps are measured.
    count: usize,
    fall: Option<u32>,
}

impl<'a> Measured<'a> {
    /// The measured part of `episode`.
    ///
    /// The fall is the first step the [`FallRule`] finds. An episode that ended with
    /// [`EndReason::Fell`] without such a step falls after its last step.
    ///
    /// # Errors
    /// [`MetricsError::Broken`] when the episode holds a number that cannot be measured, and
    /// [`MetricsError::Format`] when its ground or body breaks a rule of the format.
    pub fn of(episode: &'a Episode) -> Result<Self, MetricsError> {
        if let Some(at) = first_broken(episode) {
            return Err(MetricsError::Broken { at });
        }
        let header = episode.header();
        let rule = FallRule::new(&header.body, &header.scene.ground)?;
        let steps = episode.steps();
        let fallen = steps.iter().position(|step| rule.is_fallen(step));
        let count = fallen.unwrap_or(steps.len());
        let fell = fallen.is_some() || episode.end().reason == EndReason::Fell;
        Ok(Self {
            episode,
            count,
            fall: fell.then(|| u32::try_from(count).unwrap_or(u32::MAX)),
        })
    }

    /// The header of the episode.
    #[must_use]
    pub fn header(&self) -> &'a Header {
        self.episode.header()
    }

    /// The steps before the fall, or all of them.
    #[must_use]
    pub fn steps(&self) -> &'a [Step] {
        &self.episode.steps()[..self.count]
    }

    /// The step of the fall; none for an episode that did not fall.
    #[must_use]
    pub fn fall(&self) -> Option<u32> {
        self.fall
    }

    /// The measured time in seconds: the number of steps over the steps per second.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        steps_as_f64(self.count) / f64::from(self.header().physics.steps_per_second)
    }
}

fn steps_as_f64(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::from(u32::MAX), f64::from)
}
