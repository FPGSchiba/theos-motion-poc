//! The evaluation loop of R3 (spec §5.8, item 5): the policy plays through the environment it was
//! trained in, P08's doll through `motion_drive::episode::run`, and both are measured the same way.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use motion_drive::Stage;
use motion_drive::episode::{self, Setup};
use motion_env::Environment;
use motion_formats::conditions::Conditions;
use motion_formats::physics::PhysicsSettings;
use motion_metrics::{Episode, Input, Reference, StrikeMode, Totals};
use motion_policy::Policy;
use motion_tasks::imitation::levels::Level;
use motion_tasks::imitation::{Imitation, Task};
use rayon::prelude::*;

use super::scenes::{Controller, Job};
use crate::commands::eval::play::HeaderParts;
use crate::commands::eval::tracked::{Trained, doll_episode, level_conditions, policy_episode};

/// One episode that was played and measured; its steps are dropped.
#[derive(Debug, Clone)]
pub struct Played {
    /// What played it.
    pub controller: Controller,
    /// The name of its scene.
    pub scene: String,
    /// What the metrics add up.
    pub totals: Totals,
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
    /// Starts every job without a step, as its controller will, so that a scene the task or the
    /// world refuses is found before the first episode.
    ///
    /// # Errors
    /// The first scene that cannot be started.
    pub fn check(&self, jobs: &[Job]) -> anyhow::Result<()> {
        let mut env = Imitation::new(Arc::clone(&self.task))?;
        let mut observation = vec![0.0; env.layout().observation_size()];
        for Job { controller, stage } in jobs {
            let started = match controller {
                Controller::Policy => env
                    .reset_to(stage.clone(), &mut observation)
                    .map_err(anyhow::Error::from),
                Controller::R1Best => episode::set_up(stage, &self.physics)
                    .map(drop)
                    .map_err(anyhow::Error::from),
            };
            started.with_context(|| {
                let scene = &stage.scene.name;
                format!("{} cannot start the scene {scene}", controller.name())
            })?;
        }
        Ok(())
    }

    /// Plays and measures `jobs` on a pool of `threads` threads; the results are in their order.
    ///
    /// # Errors
    /// A pool that cannot be built, or an episode that cannot be played, measured or recorded; when
    /// several fail, any one of them.
    pub fn play_all(&self, jobs: &[Job], threads: usize) -> anyhow::Result<Vec<Played>> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .context("cannot build the pool of threads")?;
        pool.install(|| jobs.par_iter().map(|job| self.play(job)).collect())
    }

    fn play(&self, job: &Job) -> anyhow::Result<Played> {
        let scene = job.stage.scene.name.clone();
        let played = match job.controller {
            Controller::Policy => self.policy_episode(&job.stage),
            Controller::R1Best => doll_episode(&job.stage, &self.physics, &self.header.commit),
        };
        let totals = played
            .and_then(|(episode, reference)| {
                Ok(Totals::of(&Input {
                    episode: &episode,
                    strikes: StrikeMode::Search,
                    reference: reference.as_ref(),
                })?)
            })
            .with_context(|| format!("{} on the scene {scene}", job.controller.name()))?;
        Ok(Played {
            controller: job.controller,
            scene,
            totals,
        })
    }

    /// The episode of `stage` with the policy, recorded when its scene has a file.
    fn policy_episode(&self, stage: &Stage) -> anyhow::Result<(Episode, Option<Reference>)> {
        let trained = Trained {
            task: &self.task,
            policy: &self.policy,
            controller: &self.header.controller,
        };
        let conditions = level_conditions(self.level_number, self.level.helper_factor);
        let setup = Setup {
            settings: &self.physics,
            commit: &self.header.commit,
            conditions: Some(Conditions::new(conditions)),
        };
        let path = self.recordings.get(&stage.scene.name);
        policy_episode(&trained, stage, (), &setup, path.map(PathBuf::as_path))
    }
}

#[cfg(test)]
mod tests;
