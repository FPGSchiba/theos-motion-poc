//! What R4 plays (P12 spec, §5.8, items 2 to 4): the 100 strikes, each by the policy through the
//! environment it was trained in, and by P08's doll through `motion_drive::episode::run`. Both are
//! measured the same way, with one attempt per strike.
//!
//! A target comes from the clips alone, so both controllers get the same one; only the helper differs.

use std::collections::BTreeMap;

use anyhow::{Context, bail};
use motion_drive::{Driver, Stage};
use motion_formats::conditions::ConditionValue;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::HelperSettings;
use motion_metrics::{Aim, Aimed, Input, StrikeMode, Totals};
use motion_tasks::strike::files::Files;
use motion_tasks::strike::schedule::{Planned, placed};
use motion_tasks::strike::settings::{Level, Settings};
use motion_tasks::strike::{Generated, Task, generated};

use crate::commands::eval::tracked::{self, ToPlay};
use crate::commands::eval::training::conditions;

/// What drives the doll besides the clips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controller {
    /// The checkpoint, with the helper of its level.
    Policy,
    /// P08's doll at the best setting of R1.
    NoLearning,
}

impl Controller {
    /// The controller as the condition `controller` of a value names it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Policy => "policy",
            Self::NoLearning => "no_learning",
        }
    }
}

/// A strike and what it asks.
#[derive(Debug, Clone)]
pub struct Asked {
    /// The scene, body and clips.
    pub stage: Stage,
    /// The strike as the task takes it.
    pub planned: Planned,
    /// The strike as the metrics take it, with its target in the world.
    pub aim: Aim,
}

impl Asked {
    /// The name of the scene.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.stage.scene.name
    }

    /// The strike with another helper; nothing else changes.
    fn with_helper(&self, helper: Option<HelperSettings>) -> Self {
        let mut changed = self.clone();
        changed.stage.scene.helper = helper;
        changed
    }

    /// What a recording says of the strike besides its scene. A notice is the step before which the
    /// policy is told.
    fn conditions(&self) -> BTreeMap<String, ConditionValue> {
        let [x, y, z] = self.aim.target.map(f64::from);
        conditions(
            [
                ("strike_due_step", f64::from(self.planned.due)),
                ("strike_notice_step", f64::from(self.planned.told_from())),
                ("strike_target_x", x),
                ("strike_target_y", y),
                ("strike_target_z", z),
            ]
            .map(|(name, value)| (name, ConditionValue::Number(value))),
        )
    }
}

/// The 100 strikes of R4, without a helper.
///
/// # Errors
/// Clips or a body the strikes cannot be made from.
pub fn strikes(
    settings: &Settings,
    files: &Files,
    physics: &PhysicsSettings,
) -> anyhow::Result<Vec<Asked>> {
    let name = &settings.strike.part;
    let part = files
        .body
        .part_index(name)
        .with_context(|| format!("the body has no part {name:?}"))?;
    let asked = |Generated { stage, planned }: Generated| {
        let driver = Driver::new(&stage, physics)?;
        let placed = placed(&[planned], &driver, &stage.body, part)?;
        let [strike] = placed.as_slice() else {
            bail!("the scene {} has no target", stage.scene.name);
        };
        let aim = Aim {
            part: name.clone(),
            due_step: planned.due,
            notice_steps: planned.notice,
            target: strike.target,
        };
        Ok(Asked {
            stage,
            planned,
            aim,
        })
    };
    generated(settings, files, physics.steps_per_second)?
        .into_iter()
        .map(asked)
        .collect()
}

/// The seeds of `strikes`, sorted.
#[must_use]
pub fn seeds(strikes: &[Asked]) -> Vec<u64> {
    let mut seeds: Vec<u64> = strikes.iter().map(|s| s.stage.scene.seed).collect();
    seeds.sort_unstable();
    seeds
}

/// One episode to play.
#[derive(Debug, Clone)]
pub struct Job {
    /// What plays it.
    pub controller: Controller,
    /// The strike, whose helper is already that of the controller.
    pub asked: Asked,
}

/// The episodes: every strike by the policy with the helper `policy`, then every strike by the doll
/// without learning with the helper `no_learning`.
#[must_use]
pub fn jobs(
    strikes: &[Asked],
    policy: Option<HelperSettings>,
    no_learning: HelperSettings,
) -> Vec<Job> {
    [
        (Controller::Policy, policy),
        (Controller::NoLearning, Some(no_learning)),
    ]
    .into_iter()
    .flat_map(|(controller, helper)| {
        strikes.iter().map(move |strike| Job {
            controller,
            asked: strike.with_helper(helper),
        })
    })
    .collect()
}

/// One episode that was played and measured; its steps are dropped.
#[derive(Debug, Clone)]
pub struct Played {
    /// What played it.
    pub controller: Controller,
    /// What the metrics add up.
    pub totals: Totals,
    /// How the strike did against its target.
    pub aimed: Aimed,
}

/// The policy and what every episode needs.
pub type Player = tracked::Player<Task, Level>;

impl ToPlay for Job {
    type Plan = Vec<Planned>;

    fn controller(&self) -> &'static str {
        self.controller.name()
    }

    fn stage(&self) -> &Stage {
        &self.asked.stage
    }

    fn plan(&self) -> Option<Vec<Planned>> {
        (self.controller == Controller::Policy).then(|| vec![self.asked.planned])
    }

    fn conditions(&self) -> BTreeMap<String, ConditionValue> {
        self.asked.conditions()
    }
}

impl Player {
    /// Plays and measures `jobs` on a pool of `threads` threads; the results are in their order.
    ///
    /// # Errors
    /// Those of [`tracked::Player::measure_all`].
    pub fn play_all(&self, jobs: &[Job], threads: usize) -> anyhow::Result<Vec<Played>> {
        self.measure_all(jobs, threads, |job, episode, reference| {
            let aim = &job.asked.aim;
            Ok(Played {
                controller: job.controller,
                totals: Totals::of(&Input {
                    episode,
                    strikes: StrikeMode::Attempts(&[aim.attempt()]),
                    reference,
                })?,
                aimed: Aimed::of(episode, aim)?,
            })
        })
    }
}

#[cfg(test)]
mod tests;
