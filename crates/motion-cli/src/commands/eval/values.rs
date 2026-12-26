//! The values of R2 (spec §5.9): names, units and conditions exactly as the spec's table.

use std::collections::BTreeMap;
use std::time::Duration;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::Measure;
use motion_tasks::standing::Ending;

use super::play::Played;
use super::run_folder::RunFolder;

/// What the values were measured on, for their conditions and the rates.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    /// The task, such as `standing`.
    pub task: &'a str,
    /// The run folder as given with `--run`.
    pub run: &'a str,
    /// What was read from the run folder.
    pub folder: &'a RunFolder,
    /// Physics steps per second, to turn steps into seconds.
    pub steps_per_second: u32,
    /// The threads the episodes ran on.
    pub threads: usize,
    /// The wall time of all episodes.
    pub wall: Duration,
}

#[expect(
    clippy::cast_precision_loss,
    reason = "counts of steps and episodes, far below 2^53"
)]
fn float(count: u64) -> f64 {
    count as f64
}

fn text(value: &str) -> ConditionValue {
    ConditionValue::Text(value.to_owned())
}

/// The values of `played`, in the order of the spec's table.
#[must_use]
pub fn measures(played: &[Played], context: &Context<'_>) -> Vec<Measure> {
    let Context {
        task,
        run,
        folder,
        steps_per_second,
        threads,
        wall,
    } = *context;
    let base: BTreeMap<String, ConditionValue> = [
        ("task", text(task)),
        ("run", text(run)),
        (
            "checkpoint",
            ConditionValue::Number(float(folder.checkpoint.0)),
        ),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    let with = |extra: &[(&str, ConditionValue)]| {
        let mut map = base.clone();
        map.extend(extra.iter().map(|(n, v)| ((*n).to_owned(), v.clone())));
        Some(Conditions::new(map))
    };
    let eval = with(&[("threads", ConditionValue::Number(float(threads as u64)))]);
    let train = with(&[
        ("num_envs", ConditionValue::Number(float(folder.num_envs))),
        ("device", text(&folder.device)),
        (
            "torch_threads",
            ConditionValue::Number(float(folder.torch_threads)),
        ),
    ]);
    let plain = with(&[]);
    let count = |ending: Ending| float(played.iter().filter(|p| p.ending == ending).count() as u64);
    let steps: u64 = played.iter().map(|p| u64::from(p.steps)).sum();
    let episodes = float(played.len() as u64);
    let mean_seconds = if played.is_empty() {
        0.0
    } else {
        float(steps) / f64::from(steps_per_second) / episodes
    };
    // A wall time of 0 would give no finite rate.
    let wall_seconds = wall.as_secs_f64().max(1e-9);
    let training = folder.training;
    let value = |name: &str, value: f64, unit: &str, conditions: &Option<Conditions>| Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions: conditions.clone(),
    };
    vec![
        value("episodes", episodes, "count", &plain),
        value("survived", count(Ending::Survived), "count", &plain),
        value("falls", count(Ending::Fell), "count", &plain),
        value("broken", count(Ending::Broken), "count", &plain),
        value("mean_seconds_standing", mean_seconds, "s", &plain),
        value(
            "eval_steps_per_second",
            float(steps) / wall_seconds,
            "steps/s",
            &eval,
        ),
        value(
            "train_steps_per_second",
            training.steps_per_second,
            "steps/s",
            &train,
        ),
        value(
            "train_collect_steps_per_second",
            training.collect_steps_per_second,
            "steps/s",
            &train,
        ),
        value(
            "train_env_steps",
            float(training.env_steps),
            "count",
            &train,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use motion_tasks::standing::settings::Settings;

    use super::super::run_folder::Training;
    use super::*;

    const CONFIG: &str = include_str!("../../../tests/fixtures/standing-run/config.toml");

    fn folder() -> RunFolder {
        RunFolder {
            settings: Settings::from_training_config(CONFIG).expect("the fixture's settings"),
            checkpoint: (4, PathBuf::from("run/checkpoints/000004")),
            training: Training {
                env_steps: 768,
                steps_per_second: 1500.0,
                collect_steps_per_second: 6000.0,
            },
            num_envs: 8,
            device: "cpu".to_owned(),
            torch_threads: 1,
        }
    }

    fn played(seed: u64, steps: u32, ending: Ending) -> Played {
        Played {
            seed,
            steps,
            ending,
        }
    }

    fn number(value: f64) -> ConditionValue {
        ConditionValue::Number(value)
    }

    // AC: MP-09.3
    #[test]
    fn the_values_of_three_survivals_a_fall_and_a_broken_episode() {
        let folder = folder();
        let context = Context {
            task: "standing",
            run: "runs/standing",
            folder: &folder,
            steps_per_second: 60,
            threads: 3,
            wall: Duration::from_secs(2),
        };
        let all = [
            played(1, 120, Ending::Survived),
            played(2, 120, Ending::Survived),
            played(3, 120, Ending::Survived),
            played(4, 30, Ending::Fell),
            played(5, 6, Ending::Broken),
        ];
        let values = measures(&all, &context);
        let find = |name: &str| {
            values
                .iter()
                .find(|m| m.name == name)
                .unwrap_or_else(|| panic!("no value {name}"))
        };
        let expected = [
            ("episodes", 5.0, "count"),
            ("survived", 3.0, "count"),
            ("falls", 1.0, "count"),
            ("broken", 1.0, "count"),
            (
                "mean_seconds_standing",
                (2.0 + 2.0 + 2.0 + 0.5 + 0.1) / 5.0,
                "s",
            ),
            ("eval_steps_per_second", 396.0 / 2.0, "steps/s"),
            ("train_steps_per_second", 1500.0, "steps/s"),
            ("train_collect_steps_per_second", 6000.0, "steps/s"),
            ("train_env_steps", 768.0, "count"),
        ];
        assert_eq!(values.len(), expected.len());
        for (name, value, unit) in expected {
            let found = find(name);
            assert!(
                (found.value - value).abs() < 1e-9,
                "{name}: {}",
                found.value
            );
            assert_eq!(found.unit, unit, "{name}");
        }
        let base = [
            ("task", text("standing")),
            ("run", text("runs/standing")),
            ("checkpoint", number(4.0)),
        ];
        let conditions = |extra: &[(&str, ConditionValue)]| {
            let map = base
                .iter()
                .chain(extra)
                .map(|(n, v)| ((*n).to_owned(), v.clone()));
            Some(Conditions::new(map.collect()))
        };
        for name in [
            "episodes",
            "survived",
            "falls",
            "broken",
            "mean_seconds_standing",
        ] {
            assert_eq!(find(name).conditions, conditions(&[]), "{name}");
        }
        let threads = conditions(&[("threads", number(3.0))]);
        assert_eq!(find("eval_steps_per_second").conditions, threads);
        let train = conditions(&[
            ("num_envs", number(8.0)),
            ("device", text("cpu")),
            ("torch_threads", number(1.0)),
        ]);
        for name in [
            "train_steps_per_second",
            "train_collect_steps_per_second",
            "train_env_steps",
        ] {
            assert_eq!(find(name).conditions, train, "{name}");
        }
    }
}
