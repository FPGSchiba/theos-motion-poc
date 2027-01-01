//! Playing the episodes of a task that follows clips: the policy through the environment it was trained
//! in, P08's doll without learning through `motion_drive::episode::run`. What an episode is made from
//! ([`ToPlay`]) and how it is measured is the task's.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, anyhow};
use motion_drive::Stage;
use motion_drive::episode::{self, Setup};
use motion_env::Environment;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::Header;
use motion_formats::physics::PhysicsSettings;
use motion_metrics::{Episode, Reference};
use motion_policy::{Policy, World};
use motion_record::{FileRecorder, Recorder};
use motion_tasks::tracking::{Rules, Tracker};
use motion_tasks::{imitation, strike};
use rayon::prelude::*;

use super::{Chosen, end_reason};
use crate::commands::eval::play::{HeaderParts, drive};
use crate::commands::eval::training::{conditions, float};

/// An episode to play.
pub trait ToPlay: Sync {
    /// What the task asks of an episode besides its stage.
    type Plan;

    /// What plays it, as the condition `controller` of a value names it.
    fn controller(&self) -> &'static str;

    /// The scene, whose helper is already that of the controller.
    fn stage(&self) -> &Stage;

    /// The plan the policy gets; none when P08's doll plays without learning.
    fn plan(&self) -> Option<Self::Plan>;

    /// What a recording says of the episode besides its scene and the level.
    fn conditions(&self) -> BTreeMap<String, ConditionValue> {
        BTreeMap::new()
    }
}

/// A level of a task's curriculum.
pub trait TaskLevel: Copy + Sync {
    /// The share of the helper that is left.
    fn helper_factor(&self) -> f64;
}

impl TaskLevel for imitation::levels::Level {
    fn helper_factor(&self) -> f64 {
        self.helper_factor
    }
}

impl TaskLevel for strike::settings::Level {
    fn helper_factor(&self) -> f64 {
        self.helper_factor
    }
}

/// The policy with the task it was trained on, and what every episode needs.
pub struct Player<R: Rules, L> {
    /// The task of the checkpoint's level.
    pub task: Arc<R>,
    /// The checkpoint's policy.
    pub policy: Policy,
    /// The place of the checkpoint's level in the list, from 1.
    pub level_number: usize,
    /// The level itself, which says how much of the helper is left.
    pub level: L,
    /// The physics settings of every world.
    pub physics: PhysicsSettings,
    /// What the headers say of the run.
    pub header: HeaderParts,
    /// The files the policy's episodes are recorded to, by the name of the scene.
    pub recordings: BTreeMap<String, PathBuf>,
}

impl<R: Rules, L: TaskLevel> Player<R, L> {
    /// The policy of the `chosen` checkpoint, for worlds with `physics`. `task` builds the task of a
    /// level, whose number is its place in `levels`, from 1.
    ///
    /// # Errors
    /// A level that is not in the list, a task that cannot be built, and a checkpoint that cannot be
    /// read or is for another layout or other physics settings.
    pub fn of<S>(
        chosen: &Chosen<S>,
        levels: &[L],
        task: impl FnOnce(usize) -> anyhow::Result<R>,
        physics: PhysicsSettings,
        header: HeaderParts,
        recordings: BTreeMap<String, PathBuf>,
    ) -> anyhow::Result<Self> {
        let number = chosen.segment.level;
        // Refuses a level that is not in the list, which starts at 1.
        let task = Arc::new(task(number)?);
        let level = *levels.get(number - 1).context("no such level")?;
        let env = Tracker::new(Arc::clone(&task)).context("cannot build the task")?;
        let checkpoint = &chosen.folder.checkpoint.1;
        let policy = Policy::load(checkpoint, env.layout(), World::Rapier(&physics))
            .with_context(|| format!("cannot load the checkpoint {}", checkpoint.display()))?;
        Ok(Self {
            task,
            policy,
            level_number: number,
            level,
            physics,
            header,
            recordings,
        })
    }

    /// Starts every job without a step, as its controller will, so that a scene the task or the world
    /// refuses is found before the first episode.
    ///
    /// # Errors
    /// The first scene that cannot be started.
    pub fn check<J: ToPlay<Plan = R::Plan>>(&self, jobs: &[J]) -> anyhow::Result<()> {
        let mut env = Tracker::new(Arc::clone(&self.task))?;
        let mut observation = vec![0.0; env.layout().observation_size()];
        for job in jobs {
            let stage = job.stage();
            let started = match job.plan() {
                Some(plan) => env
                    .reset_to_plan(stage.clone(), plan, &mut observation)
                    .map_err(anyhow::Error::from),
                None => episode::set_up(stage, &self.physics)
                    .map(drop)
                    .map_err(anyhow::Error::from),
            };
            started.with_context(|| {
                let scene = &stage.scene.name;
                format!("{} cannot start the scene {scene}", job.controller())
            })?;
        }
        Ok(())
    }

    /// Plays `jobs` on a pool of `threads` threads and measures each with `measure`, which gets where
    /// the clips want the doll to be; the results are in the order of `jobs`.
    ///
    /// # Errors
    /// A pool that cannot be built, or an episode that cannot be played, measured or recorded; when
    /// several fail, any one of them.
    pub fn measure_all<J: ToPlay<Plan = R::Plan>, P: Send>(
        &self,
        jobs: &[J],
        threads: usize,
        measure: impl Fn(&J, &Episode, Option<&Reference>) -> anyhow::Result<P> + Sync,
    ) -> anyhow::Result<Vec<P>> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .context("cannot build the pool of threads")?;
        let one = |job: &J| {
            self.play(job)
                .and_then(|(episode, reference)| measure(job, &episode, reference.as_ref()))
                .with_context(|| {
                    let scene = &job.stage().scene.name;
                    format!("{} on the scene {scene}", job.controller())
                })
        };
        pool.install(|| jobs.par_iter().map(one).collect())
    }

    /// The episode of `job`, and where its clips want the doll to be.
    fn play<J: ToPlay<Plan = R::Plan>>(
        &self,
        job: &J,
    ) -> anyhow::Result<(Episode, Option<Reference>)> {
        match job.plan() {
            Some(plan) => self.policy_episode(job.stage(), plan, job.conditions()),
            None => self.doll_episode(job.stage()),
        }
    }

    /// The episode of `stage` and `plan` with the policy, recorded when its scene has a file. Its
    /// conditions are those of the level and `more`.
    fn policy_episode(
        &self,
        stage: &Stage,
        plan: R::Plan,
        more: BTreeMap<String, ConditionValue>,
    ) -> anyhow::Result<(Episode, Option<Reference>)> {
        let mut env = Tracker::new(Arc::clone(&self.task))?;
        let mut observation = vec![0.0; env.layout().observation_size()];
        env.reset_to_plan(stage.clone(), plan, &mut observation)?;
        let mut conditions = self.level_conditions();
        conditions.extend(more);
        let setup = self.setup(Some(Conditions::new(conditions)));
        let header = Header {
            controller: self.header.controller.clone(),
            rewards: env.reward_terms().to_vec(),
            ..episode::header(stage, &setup, env.start())
        };
        let record = self.recordings.get(&stage.scene.name);
        let mut recorder = record
            .map(|path| FileRecorder::create(path, &header).map(Box::new))
            .transpose()?;
        let mut steps = Vec::new();
        drive(&self.policy, &mut env, &mut observation, |step| {
            if let Some(recorder) = recorder.as_mut() {
                recorder.step(step)?;
            }
            steps.push(step.clone());
            Ok(())
        })?;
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

    /// The episode of `stage` with P08's doll, without learning, as `motion sweep` plays it.
    fn doll_episode(&self, stage: &Stage) -> anyhow::Result<(Episode, Option<Reference>)> {
        let played = episode::run(stage, &self.setup(None), None)?;
        Ok((played.episode, played.reference))
    }

    fn setup(&self, conditions: Option<Conditions>) -> Setup<'_> {
        Setup {
            settings: &self.physics,
            commit: &self.header.commit,
            conditions,
        }
    }

    /// The conditions every recording of a policy has: the place of its level in the list, from 1, and
    /// the share of the helper that the level leaves.
    fn level_conditions(&self) -> BTreeMap<String, ConditionValue> {
        let number = float(self.level_number as u64);
        conditions([
            ("level", ConditionValue::Number(number)),
            (
                "helper_factor",
                ConditionValue::Number(self.level.helper_factor()),
            ),
        ])
    }
}
