//! The values of R3 (spec §5.8): everything P07 computes per controller and group, the share of
//! help R1 needed, the level of the checkpoint, and the training values, with the conditions of
//! Decision 10.

use std::collections::BTreeMap;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::Measure;
use motion_metrics::{MetricsError, Totals};
use motion_tasks::imitation::settings::Settings;

use super::play::Played;
use super::scenes::{Controller, Groups};
use crate::commands::eval::checkpoints::{Rule, Segment};
use crate::commands::eval::run_folder::RunFolder;
use crate::commands::eval::training::{float, training_values};

/// What the values besides the groups are made from.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    /// The task, such as `imitation`.
    pub task: &'a str,
    /// The run folder as given with `--run`.
    pub run: &'a str,
    /// What was read from the run folder.
    pub folder: &'a RunFolder<Settings>,
    /// The segment that ended with the checkpoint.
    pub segment: &'a Segment,
    /// By which rule the checkpoint was chosen.
    pub rule: Rule,
    /// The share of the helper that the level leaves.
    pub helper_factor: f64,
    /// `best_helper_share` of the results of R1, in %.
    pub r1_helper_share: f64,
}

fn text(value: &str) -> ConditionValue {
    ConditionValue::Text(value.to_owned())
}

fn conditions<const N: usize>(
    pairs: [(&str, ConditionValue); N],
) -> BTreeMap<String, ConditionValue> {
    pairs
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// The values of `played`: the groups of the policy, then those of the best setting of R1, each in
/// the order of `groups`; then the single values. A group a controller did not play is left out.
///
/// # Errors
/// [`MetricsError::ReservedCondition`], which these conditions do not cause.
pub fn measures(
    played: &[Played],
    groups: &Groups,
    context: &Context<'_>,
) -> Result<Vec<Measure>, MetricsError> {
    let mut values = Vec::new();
    for controller in [Controller::Policy, Controller::R1Best] {
        for (group, scenes) in groups.iter() {
            // In the order of the episodes, so that a sum does not depend on the threads.
            let mut totals = played
                .iter()
                .filter(|p| p.controller == controller && scenes.contains(&p.scene))
                .map(|p| p.totals.clone())
                .peekable();
            if totals.peek().is_none() {
                continue;
            }
            let sum = totals.fold(Totals::default(), |all, one| all + one);
            values.extend(sum.measures(&Conditions::new(conditions([
                ("controller", text(controller.name())),
                ("scenes", text(group)),
            ])))?);
        }
    }
    values.extend(single(context));
    Ok(values)
}

/// `r1_best_helper_share`, `level`, `helper_factor`, `level_passed` and the training values.
fn single(context: &Context<'_>) -> Vec<Measure> {
    let Context {
        task,
        run,
        folder,
        segment,
        rule,
        helper_factor,
        r1_helper_share,
    } = *context;
    let base = conditions([
        ("task", text(task)),
        ("run", text(run)),
        (
            "checkpoint",
            ConditionValue::Number(float(folder.checkpoint.0)),
        ),
        ("checkpoint_rule", text(rule.text())),
    ]);
    let of_checkpoint = Some(Conditions::new(base.clone()));
    let measure = |name: &str, value, unit: &str, conditions| Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions,
    };
    let level = float(segment.level as u64);
    let passed = f64::from(u8::from(segment.passed));
    let mut values = vec![
        measure("r1_best_helper_share", r1_helper_share, "%", None),
        measure("level", level, "1", of_checkpoint.clone()),
        measure("helper_factor", helper_factor, "1", of_checkpoint.clone()),
        measure("level_passed", passed, "1", of_checkpoint),
    ];
    values.extend(training_values(&base, folder));
    values
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::commands::eval::run_folder::Training;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const CONFIG: &str = include_str!("../../../../tests/fixtures/imitation-run/config.toml");

    fn folder() -> Result<RunFolder<Settings>, Box<dyn std::error::Error>> {
        Ok(RunFolder {
            settings: Settings::from_training_config(CONFIG)?,
            checkpoint: (4, PathBuf::from("run/checkpoints/000004")),
            training: Training {
                env_steps: 768,
                steps_per_second: 1500.0,
                collect_steps_per_second: 6000.0,
            },
            num_envs: 8,
            device: "cpu".to_owned(),
            torch_threads: 1,
        })
    }

    /// The single values of a checkpoint of level 2, by name.
    fn of(passed: bool, rule: Rule) -> Result<BTreeMap<String, Measure>, TestError> {
        let folder = folder()?;
        let segment = Segment {
            level: 2,
            success: Some(0.5),
            episodes: 9,
            passed,
        };
        let context = Context {
            task: "imitation",
            run: "runs/imitation",
            folder: &folder,
            segment: &segment,
            rule,
            helper_factor: 0.45,
            r1_helper_share: 60.5,
        };
        let values = single(&context);
        Ok(values.into_iter().map(|m| (m.name.clone(), m)).collect())
    }

    type TestError = Box<dyn std::error::Error>;

    // AC: MP-10.3
    #[test]
    fn the_single_values_say_what_was_played_and_by_which_rule() -> TestResult {
        let values = of(true, Rule::NewestPassed)?;
        let numbers = [
            ("r1_best_helper_share", 60.5, "%"),
            ("level", 2.0, "1"),
            ("helper_factor", 0.45, "1"),
            ("level_passed", 1.0, "1"),
            ("train_steps_per_second", 1500.0, "steps/s"),
            ("train_collect_steps_per_second", 6000.0, "steps/s"),
            ("train_env_steps", 768.0, "count"),
        ];
        assert_eq!(values.len(), numbers.len());
        for (name, number, unit) in numbers {
            assert!((values[name].value - number).abs() < 1e-12, "{name}");
            assert_eq!(values[name].unit, unit, "{name}");
        }
        let base = conditions([
            ("task", text("imitation")),
            ("run", text("runs/imitation")),
            ("checkpoint", ConditionValue::Number(4.0)),
            ("checkpoint_rule", text("newest passed")),
        ]);
        assert_eq!(values["r1_best_helper_share"].conditions, None);
        for name in ["level", "helper_factor", "level_passed"] {
            let expected = Some(Conditions::new(base.clone()));
            assert_eq!(values[name].conditions, expected, "{name}");
        }
        let mut training = base;
        training.extend(conditions([
            ("num_envs", ConditionValue::Number(8.0)),
            ("device", text("cpu")),
            ("torch_threads", ConditionValue::Number(1.0)),
        ]));
        let expected = Some(Conditions::new(training));
        assert_eq!(values["train_env_steps"].conditions, expected);
        Ok(())
    }

    // AC: MP-10.3
    #[test]
    fn a_checkpoint_that_was_not_passed_says_so() -> TestResult {
        for (rule, says) in [
            (Rule::NewestNonePassed, "newest, none passed"),
            (Rule::Named, "named"),
        ] {
            let values = of(false, rule)?;
            assert!(values["level_passed"].value.abs() < 1e-12);
            let given = values["level"].conditions.as_ref().ok_or("conditions")?;
            assert_eq!(given.get("checkpoint_rule"), Some(&text(says)));
        }
        Ok(())
    }
}
