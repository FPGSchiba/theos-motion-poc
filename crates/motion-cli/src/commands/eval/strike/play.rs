//! What R4 plays (P12 spec, §5.8, items 2 to 4): the 100 strikes, each by the policy through the
//! environment it was trained in, and by P08's doll through `motion_drive::episode::run`. Both are
//! measured the same way, with one attempt per strike.
//!
//! A target comes from the clips alone, so both controllers get the same one; only the helper differs.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, bail};
use motion_drive::episode::{self, Setup};
use motion_drive::{Driver, Stage};
use motion_env::Environment;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::HelperSettings;
use motion_metrics::{Aim, Aimed, Episode, Input, Reference, StrikeMode, Totals};
use motion_policy::Policy;
use motion_tasks::strike::files::Files;
use motion_tasks::strike::schedule::{Planned, placed};
use motion_tasks::strike::settings::{Level, Settings};
use motion_tasks::strike::{Generated, StrikeEnv, Task, generated};

use crate::commands::eval::play::HeaderParts;
use crate::commands::eval::tracked::{
    Trained, doll_episode, in_parallel, level_conditions, policy_episode,
};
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

/// The policy with the task it was trained on, and what every episode needs.
pub struct Player {
    /// The task of the checkpoint's level.
    pub task: Arc<Task>,
    /// The checkpoint's policy.
    pub policy: Policy,
    /// The place of the checkpoint's level in the list, from 1.
    pub level_number: usize,
    /// The level itself, which says how much of the helper is left.
    pub level: Level,
    /// The physics settings of every world.
    pub physics: PhysicsSettings,
    /// What the headers say of the run.
    pub header: HeaderParts,
    /// The files the policy's episodes are recorded to, by the name of the scene.
    pub recordings: BTreeMap<String, PathBuf>,
}

impl Player {
    /// Starts every job without a step, as its controller will, so that a strike the task or the
    /// world refuses is found before the first episode.
    ///
    /// # Errors
    /// The first strike that cannot be started.
    pub fn check(&self, jobs: &[Job]) -> anyhow::Result<()> {
        let mut env = StrikeEnv::new(Arc::clone(&self.task))?;
        let mut observation = vec![0.0; env.layout().observation_size()];
        for Job { controller, asked } in jobs {
            let stage = &asked.stage;
            let started = match controller {
                Controller::Policy => env
                    .reset_to_plan(stage.clone(), vec![asked.planned], &mut observation)
                    .map_err(anyhow::Error::from),
                Controller::NoLearning => episode::set_up(stage, &self.physics)
                    .map(drop)
                    .map_err(anyhow::Error::from),
            };
            started.with_context(|| {
                let scene = asked.name();
                format!("{} cannot start the scene {scene}", controller.name())
            })?;
        }
        Ok(())
    }

    /// Plays and measures `jobs` on a pool of `threads` threads; the results are in their order.
    ///
    /// # Errors
    /// Those of [`in_parallel`], for an episode that cannot be played, measured or recorded.
    pub fn play_all(&self, jobs: &[Job], threads: usize) -> anyhow::Result<Vec<Played>> {
        in_parallel(jobs, threads, |job| {
            self.play(job).with_context(|| {
                let scene = job.asked.name();
                format!("{} on the scene {scene}", job.controller.name())
            })
        })
    }

    fn play(&self, job: &Job) -> anyhow::Result<Played> {
        let Job { controller, asked } = job;
        let (episode, reference) = match controller {
            Controller::Policy => self.policy_episode(asked)?,
            Controller::NoLearning => {
                doll_episode(&asked.stage, &self.physics, &self.header.commit)?
            }
        };
        let totals = Totals::of(&Input {
            episode: &episode,
            strikes: StrikeMode::Attempts(&[asked.aim.attempt()]),
            reference: reference.as_ref(),
        })?;
        Ok(Played {
            controller: *controller,
            totals,
            aimed: Aimed::of(&episode, &asked.aim)?,
        })
    }

    /// The episode of `asked` with the policy, recorded when its scene has a file.
    fn policy_episode(&self, asked: &Asked) -> anyhow::Result<(Episode, Option<Reference>)> {
        let trained = Trained {
            task: &self.task,
            policy: &self.policy,
            controller: &self.header.controller,
        };
        let mut conditions = level_conditions(self.level_number, self.level.helper_factor);
        conditions.extend(asked.conditions());
        let setup = Setup {
            settings: &self.physics,
            commit: &self.header.commit,
            conditions: Some(Conditions::new(conditions)),
        };
        let path = self.recordings.get(asked.name()).map(PathBuf::as_path);
        policy_episode(&trained, &asked.stage, vec![asked.planned], &setup, path)
    }
}

#[cfg(test)]
mod tests;
