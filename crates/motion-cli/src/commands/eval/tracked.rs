//! What the evaluations of the tasks that follow clips share, generic over the task's settings or its
//! rules: the chosen checkpoint, the best setting of R1 and the values about the checkpoint are here, the
//! episodes of both controllers in `tracked/player.rs`, and what the commands write in
//! `tracked/command.rs`.

mod command;
mod player;

use std::path::Path;

use anyhow::{Context, bail, ensure};
use motion_drive::sweep::{BestOfResults, Plan, best_of_results};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::EndReason;
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Measure, Physics};
use motion_tasks::TaskError;
use motion_tasks::tracking::Ending;

pub use command::{Target, outputs, recordings};
pub use player::{Player, ToPlay};

use super::checkpoints::{Rule, Segment, newest_passed_or_named};
use super::play::HeaderParts;
use super::run_folder::{self, RunFolder};
use super::training::{conditions, float, text, training_values};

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

    /// What the headers of the policy's recordings say; `run` is the run folder as given with `--run`.
    pub fn header(&self, run: &str, commit: &str) -> HeaderParts {
        HeaderParts {
            controller: format!("policy {run}/{}", self.folder.checkpoint.0),
            commit: commit.to_owned(),
        }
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
