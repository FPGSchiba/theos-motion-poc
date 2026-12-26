//! The evaluation loop of R3 (spec §5.8, item 5): the policy plays through the environment it was
//! trained in, P08's doll through `motion_drive::episode::run`, and both are measured the same way.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, anyhow, bail};
use motion_drive::Stage;
use motion_drive::episode::{self, Setup};
use motion_env::{Environment, Outcome, scale_action};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{EndReason, Header, Step};
use motion_formats::physics::PhysicsSettings;
use motion_metrics::{Episode, Input, Reference, StrikeMode, Totals};
use motion_policy::Policy;
use motion_record::{FileRecorder, Recorder};
use motion_tasks::imitation::levels::Level;
use motion_tasks::imitation::{Ending, Imitation, Task};
use rayon::prelude::*;

use super::scenes::{Controller, Job};
use crate::commands::eval::training::float;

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

/// The parts of a recording's header that come from the run, not from the episode.
#[derive(Debug, Clone)]
pub struct HeaderParts {
    /// What drove the motors: `policy <run>/<checkpoint>`.
    pub controller: String,
    /// The full git commit of the code that runs.
    pub commit: String,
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
    /// Starts every job of the policy in `jobs` without a step, so that a scene the task or the
    /// world refuses is found before the first episode.
    ///
    /// # Errors
    /// The first scene that cannot be started.
    pub fn check(&self, jobs: &[Job]) -> anyhow::Result<()> {
        let mut env = Imitation::new(Arc::clone(&self.task))?;
        let mut observation = vec![0.0; env.layout().observation_size()];
        for job in jobs.iter().filter(|j| j.controller == Controller::Policy) {
            env.reset_to(job.stage.clone(), &mut observation)
                .with_context(|| format!("cannot start the scene {}", job.stage.scene.name))?;
        }
        Ok(())
    }

    /// Plays and measures `jobs` on a pool of `threads` threads; the results are in their order.
    ///
    /// # Errors
    /// A pool that cannot be built, or the first episode that cannot be played, measured or
    /// recorded.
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
            Controller::R1Best => self.r1_best_episode(&job.stage),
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

    /// The episode of `stage` with P08's doll, as `motion sweep` plays it.
    fn r1_best_episode(&self, stage: &Stage) -> anyhow::Result<(Episode, Option<Reference>)> {
        let setup = Setup {
            settings: &self.physics,
            commit: &self.header.commit,
            conditions: None,
        };
        let played = episode::run(stage, &setup, None)?;
        Ok((played.episode, played.reference))
    }

    /// The episode of `stage` with the policy: its output, scaled, corrects the clip until the
    /// episode ends.
    fn policy_episode(&self, stage: &Stage) -> anyhow::Result<(Episode, Option<Reference>)> {
        let mut env = Imitation::new(Arc::clone(&self.task))?;
        let mut observation = vec![0.0; env.layout().observation_size()];
        env.reset_to(stage.clone(), &mut observation)?;
        let header = self.header_of(stage, &env);
        let path = self.recordings.get(&stage.scene.name);
        let mut recorder = path
            .map(|path| FileRecorder::create(path, &header).map(Box::new))
            .transpose()?;
        let record = |step: &Step| -> anyhow::Result<()> {
            if let Some(recorder) = recorder.as_mut() {
                recorder.step(step)?;
            }
            Ok(())
        };
        let steps = self.drive(&mut env, &mut observation, record)?;
        let reason = end_reason(env.ending())?;
        if let Some(recorder) = recorder {
            recorder.finish(reason)?;
        }
        let driver = env
            .driver()
            .ok_or_else(|| anyhow!("the task has no episode"))?;
        let reference = episode::reference_of(stage, driver)?;
        Ok((Episode::new(header, steps, reason)?, reference))
    }

    /// Steps `env` until its episode ends; `record` gets every step, and all are given back.
    fn drive(
        &self,
        env: &mut Imitation,
        observation: &mut [f32],
        mut record: impl FnMut(&Step) -> anyhow::Result<()>,
    ) -> anyhow::Result<Vec<Step>> {
        let layout = env.layout().clone();
        let mut action = vec![0.0; layout.action_size()];
        let mut rewards = vec![0.0; env.reward_terms().len()];
        let mut steps = Vec::new();
        loop {
            let output = self.policy.act(observation)?;
            scale_action(&layout, &output, &mut action)?;
            let outcome = env.step(&action, observation, &mut rewards)?;
            record(env.last_step())?;
            steps.push(env.last_step().clone());
            if outcome != Outcome::Running {
                return Ok(steps);
            }
        }
    }

    /// The header of the episode `env` has just been reset to.
    fn header_of(&self, stage: &Stage, env: &Imitation) -> Header {
        let conditions = [
            ("level", float(self.level_number as u64)),
            ("helper_factor", self.level.helper_factor),
        ]
        .map(|(name, value)| (name.to_owned(), ConditionValue::Number(value)));
        let setup = Setup {
            settings: &self.physics,
            commit: &self.header.commit,
            conditions: Some(Conditions::new(conditions.into())),
        };
        Header {
            controller: self.header.controller.clone(),
            rewards: env.reward_terms().to_vec(),
            ..episode::header(stage, &setup, env.start())
        }
    }
}

/// The end reason of an episode, as `motion_drive::episode::run` would give it: a broken one was
/// stopped. An evaluation is never lost.
fn end_reason(ending: Option<Ending>) -> anyhow::Result<EndReason> {
    match ending {
        Some(Ending::Survived) => Ok(EndReason::Finished),
        Some(Ending::Fell) => Ok(EndReason::Fell),
        Some(Ending::Broken) => Ok(EndReason::Stopped),
        Some(Ending::Lost) | None => bail!("the episode ended as {ending:?} in an evaluation"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC: MP-10.3
    #[test]
    fn an_evaluation_ends_as_an_episode_of_p08_and_is_never_lost() {
        for (ending, reason) in [
            (Ending::Survived, EndReason::Finished),
            (Ending::Fell, EndReason::Fell),
            (Ending::Broken, EndReason::Stopped),
        ] {
            assert_eq!(end_reason(Some(ending)).ok(), Some(reason));
        }
        for wrong in [Some(Ending::Lost), None] {
            assert!(end_reason(wrong).is_err(), "{wrong:?}");
        }
    }
}
