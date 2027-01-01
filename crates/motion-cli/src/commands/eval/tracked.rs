//! What the evaluations of the tasks that follow clips share, generic over the task's settings or its
//! [`Rules`]: the chosen checkpoint, the best setting of R1, the episodes of both controllers, and the
//! values about the checkpoint. Also the steps their commands have in common: the outputs, loading the
//! policy and the pool of threads.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, anyhow, bail, ensure};
use motion_drive::Stage;
use motion_drive::episode::{self, Setup};
use motion_drive::sweep::{BestOfResults, Plan, best_of_results};
use motion_env::Environment;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{EndReason, Header};
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Measure, Physics};
use motion_metrics::{Episode, Reference};
use motion_policy::{Policy, World};
use motion_record::{FileRecorder, Recorder};
use motion_tasks::TaskError;
use motion_tasks::tracking::{Ending, Rules, Tracker};
use rayon::prelude::*;

use super::checkpoints::{Rule, Segment, newest_passed_or_named};
use super::play::drive;
use super::run_folder::{self, RunFolder};
use super::training::{conditions, float, text, training_values};
use crate::commands::outputs::{Output, Outputs};

/// The plan of R1: its grid holds the best setting, and its scenes are the fixed ones of R3. No
/// option, so that nobody can pick other scenes.
const PLAN: &str = "scenes/r1.sweep.ron";

/// The run folder, and how its checkpoint was chosen and did.
pub struct Chosen<S> {
    /// What was read from the run folder; `S` is the settings of the task.
    pub folder: RunFolder<S>,
    /// The segment that ended with the checkpoint.
    pub segment: Segment,
    /// By which rule the checkpoint was chosen.
    pub rule: Rule,
}

impl<S> Chosen<S> {
    /// Reads the run folder `run` of `task` with the iteration `checkpoint`, or the newest whose level
    /// was passed, and warns when the level of the checkpoint was not passed.
    ///
    /// # Errors
    /// Those of [`run_folder::read`] and [`newest_passed_or_named`].
    pub fn of(
        run: &Path,
        task: &str,
        checkpoint: Option<u64>,
        settings: fn(&str) -> Result<S, TaskError>,
    ) -> anyhow::Result<Self> {
        let mut how = None;
        let folder = run_folder::read(run, task, settings, |at, found| {
            let (iteration, path, segment, rule) = newest_passed_or_named(at, found, checkpoint)?;
            how = Some((segment, rule));
            Ok((iteration, path))
        })?;
        let (segment, rule) = how.context("no checkpoint was chosen")?;
        if !segment.passed {
            tracing::warn!(
                "the level {} of checkpoint {} was not passed ({}): the policy is judged with help \
                 it has not been shown to manage",
                segment.level,
                folder.checkpoint.0,
                rule.text()
            );
        }
        Ok(Self {
            folder,
            segment,
            rule,
        })
    }
}

/// The plan of R1 and the best setting that follows from the results in `path`, which must have
/// been measured in a world with the settings `physics`.
///
/// # Errors
/// Results or a plan that cannot be read or are not valid, results of other physics, and results the
/// best setting does not follow from.
pub fn best_of_r1(path: &Path, physics: &PhysicsSettings) -> anyhow::Result<(Plan, BestOfResults)> {
    let read = |path: &Path| {
        std::fs::read_to_string(path).with_context(|| {
            format!(
                "cannot read {}; run from the root of the checkout",
                path.display()
            )
        })
    };
    let results = results::load(&read(path)?)
        .with_context(|| format!("the results of R1 in {} are not valid", path.display()))?;
    let Physics::Rapier(measured) = &results.physics else {
        bail!("the results of R1 in {} used no physics", path.display());
    };
    let differences = measured.differences(physics);
    ensure!(
        differences.is_empty(),
        "the results of R1 in {} have other physics settings: {differences:?}",
        path.display()
    );
    let plan = Plan::parse(&read(Path::new(PLAN))?)
        .with_context(|| format!("the plan {PLAN} is not valid"))?;
    let best = best_of_results(&results, &plan).with_context(|| {
        format!(
            "cannot take the best setting from {} and {PLAN}",
            path.display()
        )
    })?;
    Ok((plan, best))
}

/// What `--out` and `--record` say a command will write, checked as far as it is known: the
/// recordings are added by [`recordings`].
///
/// # Errors
/// A path that cannot be written to.
pub fn outputs(out: &Path, record: Option<&Path>) -> anyhow::Result<Outputs> {
    let record = record.map(|p| Output::new("--record", p)).transpose()?;
    let outputs = Outputs {
        files: vec![Output::new("--out", out)?],
        folders: record.into_iter().collect(),
    };
    outputs.check()?;
    Ok(outputs)
}

/// The files of the policy's episodes of `scenes`, by scene; none without `--record`. They are added
/// to `outputs`, which is checked again.
///
/// # Errors
/// A recording that cannot be written, such as one that exists.
pub fn recordings<'a>(
    outputs: &mut Outputs,
    scenes: impl IntoIterator<Item = &'a str>,
) -> anyhow::Result<BTreeMap<String, PathBuf>> {
    let mut paths = BTreeMap::new();
    if let Some(folder) = outputs.folders.first() {
        for name in scenes {
            let file = folder.file("a recording", &format!("{name}.episode.msgpack"))?;
            paths.insert(name.to_owned(), file.path.clone());
            outputs.files.push(file);
        }
    }
    outputs.check()?;
    Ok(paths)
}

/// The policy in the folder `checkpoint`, for the layout of `env` and worlds with `physics`.
///
/// # Errors
/// A checkpoint that cannot be read, or that is for another layout or other physics settings.
pub fn policy_of(
    checkpoint: &Path,
    env: &impl Environment,
    physics: &PhysicsSettings,
) -> anyhow::Result<Policy> {
    Policy::load(checkpoint, env.layout(), World::Rapier(physics))
        .with_context(|| format!("cannot load the checkpoint {}", checkpoint.display()))
}

/// What `play` gives for each of `jobs`, in their order, on a pool of `threads` threads.
///
/// # Errors
/// A pool that cannot be built, or a job that fails; when several fail, any one of them.
pub fn in_parallel<J: Sync, P: Send>(
    jobs: &[J],
    threads: usize,
    play: impl Fn(&J) -> anyhow::Result<P> + Send + Sync,
) -> anyhow::Result<Vec<P>> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .context("cannot build the pool of threads")?;
    pool.install(|| jobs.par_iter().map(play).collect())
}

/// A policy with the task it is played on.
pub struct Trained<'a, R: Rules> {
    /// The task of the checkpoint's level.
    pub task: &'a Arc<R>,
    /// The checkpoint's policy.
    pub policy: &'a Policy,
    /// What the headers call it: `policy <run>/<checkpoint>`.
    pub controller: &'a str,
}

/// The episode of `stage` and `plan` with the policy of `trained`, and where its clips want the doll to
/// be. The header has the commit and the conditions of `setup`, whose physics settings are those of
/// the task; the episode is recorded to the file `record`, when given.
///
/// # Errors
/// A stage or plan the task refuses, a policy or step that fails, a recording that cannot be written,
/// and a step the episode contract refuses.
pub fn policy_episode<R: Rules>(
    trained: &Trained<'_, R>,
    stage: &Stage,
    plan: R::Plan,
    setup: &Setup<'_>,
    record: Option<&Path>,
) -> anyhow::Result<(Episode, Option<Reference>)> {
    let mut env = Tracker::new(Arc::clone(trained.task))?;
    let mut observation = vec![0.0; env.layout().observation_size()];
    env.reset_to_plan(stage.clone(), plan, &mut observation)?;
    let header = Header {
        controller: trained.controller.to_owned(),
        rewards: env.reward_terms().to_vec(),
        ..episode::header(stage, setup, env.start())
    };
    let mut recorder = record
        .map(|path| FileRecorder::create(path, &header).map(Box::new))
        .transpose()?;
    let mut steps = Vec::new();
    drive(trained.policy, &mut env, &mut observation, |step| {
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

/// The episode of `stage` with P08's doll, without learning, as `motion sweep` plays it, and where its
/// clips want the doll to be.
///
/// # Errors
/// Those of [`motion_drive::episode::run`].
pub fn doll_episode(
    stage: &Stage,
    physics: &PhysicsSettings,
    commit: &str,
) -> anyhow::Result<(Episode, Option<Reference>)> {
    let setup = Setup {
        settings: physics,
        commit,
        conditions: None,
    };
    let played = episode::run(stage, &setup, None)?;
    Ok((played.episode, played.reference))
}

/// The end reason of an episode, as `motion_drive::episode::run` would give it: a broken one was
/// stopped. An evaluation is never lost.
///
/// # Errors
/// An episode that was lost or has not ended.
pub fn end_reason(ending: Option<Ending>) -> anyhow::Result<EndReason> {
    match ending {
        Some(Ending::Survived) => Ok(EndReason::Finished),
        Some(Ending::Fell) => Ok(EndReason::Fell),
        Some(Ending::Broken) => Ok(EndReason::Stopped),
        Some(Ending::Lost) | None => bail!("the episode ended as {ending:?} in an evaluation"),
    }
}

/// The conditions every recording of a policy has: the place of its level in the list, from 1, and the
/// share of the helper that the level leaves. A task may add its own.
#[must_use]
pub fn level_conditions(level: usize, helper_factor: f64) -> BTreeMap<String, ConditionValue> {
    conditions([
        ("level", ConditionValue::Number(float(level as u64))),
        ("helper_factor", ConditionValue::Number(helper_factor)),
    ])
}

/// The checkpoint that was played, for the values about it.
pub struct Checkpoint<'a, S> {
    /// The task, such as `imitation`.
    pub task: &'a str,
    /// The run folder as given with `--run`.
    pub run: &'a str,
    /// What was read from the run folder.
    pub folder: &'a RunFolder<S>,
    /// The segment that ended with the checkpoint.
    pub segment: &'a Segment,
    /// By which rule the checkpoint was chosen.
    pub rule: Rule,
    /// The share of the helper that the level leaves.
    pub helper_factor: f64,
}

/// `level`, `helper_factor`, `level_passed` and the training values, in this order.
#[must_use]
pub fn checkpoint_values<S>(checkpoint: &Checkpoint<'_, S>) -> Vec<Measure> {
    let Checkpoint {
        task,
        run,
        folder,
        segment,
        rule,
        helper_factor,
    } = *checkpoint;
    let base = conditions([
        ("task", text(task)),
        ("run", text(run)),
        (
            "checkpoint",
            ConditionValue::Number(float(folder.checkpoint.0)),
        ),
        ("checkpoint_rule", text(rule.text())),
    ]);
    let of_checkpoint = Conditions::new(base.clone());
    let measure = |name: &str, value| Measure {
        name: name.to_owned(),
        value,
        unit: "1".to_owned(),
        conditions: Some(of_checkpoint.clone()),
    };
    let mut values = vec![
        measure("level", float(segment.level as u64)),
        measure("helper_factor", helper_factor),
        measure("level_passed", f64::from(u8::from(segment.passed))),
    ];
    values.extend(training_values(&base, folder));
    values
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
