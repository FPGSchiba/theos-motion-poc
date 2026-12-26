//! The trainer's run folder, as `motion eval` reads it (spec §5.9, item 1): the task's settings and
//! the run's shape from `config.toml`, the checkpoint, and the training throughput from
//! `log.jsonl` (Decision 9).

use std::path::{Path, PathBuf};

use anyhow::{Context, bail, ensure};
use motion_tasks::TaskError;
use serde::Deserialize;

/// The config the trainer copied into the run folder.
const CONFIG: &str = "config.toml";
/// The record of the run's starts; only its presence and form are checked.
const RUN: &str = "run.json";
/// One JSON line per iteration.
const LOG: &str = "log.jsonl";
/// The folder of the checkpoints, each named by its iteration with at least six digits.
const CHECKPOINTS: &str = "checkpoints";
/// The fewest digits of a checkpoint's name (the trainer writes `{iteration:06d}`).
const NAME_DIGITS: usize = 6;

/// What `motion eval` needs of a run folder; `S` is the settings of the task.
#[derive(Debug, Clone)]
pub struct RunFolder<S> {
    /// The task's settings, from `[env.args.settings]` of `config.toml`.
    pub settings: S,
    /// The iteration of the chosen checkpoint and its folder.
    pub checkpoint: (u64, PathBuf),
    /// The training throughput up to that checkpoint.
    pub training: Training,
    /// `env.num_envs` of `config.toml`.
    pub num_envs: u64,
    /// `device` of `config.toml` (`"cpu"` when it is not given, as the trainer reads it).
    pub device: String,
    /// `torch_threads` of `config.toml`.
    pub torch_threads: u64,
}

/// The training throughput up to a checkpoint (Decision 9).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Training {
    /// `env_steps` of the log line of the checkpoint's iteration.
    pub env_steps: u64,
    /// `env_steps` over the sum of `collect_seconds + learn_seconds` up to that line.
    pub steps_per_second: f64,
    /// `env_steps` over the sum of `collect_seconds` up to that line.
    pub collect_steps_per_second: f64,
}

/// The keys of `config.toml` besides the task's settings; others are the trainer's business.
#[derive(Deserialize)]
struct Config {
    #[serde(default = "cpu")]
    device: String,
    torch_threads: u64,
    env: ConfigEnv,
}

fn cpu() -> String {
    "cpu".to_owned()
}

#[derive(Deserialize)]
struct ConfigEnv {
    num_envs: u64,
    args: ConfigArgs,
}

#[derive(Deserialize)]
struct ConfigArgs {
    task: String,
}

/// The numbers of a log line that the throughput needs.
#[derive(Deserialize)]
struct LogLine {
    iteration: u64,
    env_steps: u64,
    collect_seconds: f64,
    learn_seconds: f64,
}

/// Reads the run folder `run` for `task`. `settings` reads the task's settings from the text of
/// `config.toml`; `choose` gets the folder of the checkpoints and those found in it, the oldest
/// first, and picks one.
///
/// # Errors
/// A file that cannot be read or has not the expected form, a config of another task, no
/// checkpoint or not the one `choose` wants, or a log without the lines up to the checkpoint.
pub fn read<S>(
    run: &Path,
    task: &str,
    settings: fn(&str) -> Result<S, TaskError>,
    choose: impl FnOnce(&Path, &[(u64, PathBuf)]) -> anyhow::Result<(u64, PathBuf)>,
) -> anyhow::Result<RunFolder<S>> {
    let config_path = run.join(CONFIG);
    let text = std::fs::read_to_string(&config_path)
        .with_context(|| format!("cannot read {}", config_path.display()))?;
    let config: Config =
        toml::from_str(&text).with_context(|| format!("{} is not valid", config_path.display()))?;
    ensure!(
        config.env.args.task == task,
        "{} is a run of the task {:?}, not of {task:?}",
        run.display(),
        config.env.args.task
    );
    let settings = settings(&text)
        .with_context(|| format!("the settings in {} are not valid", config_path.display()))?;
    check_run_json(&run.join(RUN))?;
    let checkpoints_folder = run.join(CHECKPOINTS);
    let found = checkpoints(&checkpoints_folder)?;
    let checkpoint = choose(&checkpoints_folder, &found)?;
    let training = training(&run.join(LOG), checkpoint.0)?;
    Ok(RunFolder {
        settings,
        checkpoint,
        training,
        num_envs: config.env.num_envs,
        device: config.device,
        torch_threads: config.torch_threads,
    })
}

/// Refuses a folder without a `run.json` that is a JSON object: it is no run folder.
fn check_run_json(path: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read {}: is this a run folder?", path.display()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).with_context(|| format!("{} is not JSON", path.display()))?;
    ensure!(value.is_object(), "{} is not a JSON object", path.display());
    Ok(())
}

/// The checkpoints in `folder` by iteration, the oldest first; unfinished ones (`.tmp`) are left
/// out by their names.
fn checkpoints(folder: &Path) -> anyhow::Result<Vec<(u64, PathBuf)>> {
    let entries = std::fs::read_dir(folder)
        .with_context(|| format!("cannot read the checkpoints in {}", folder.display()))?;
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.with_context(|| format!("cannot read {}", folder.display()))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let is_name = name.len() >= NAME_DIGITS && name.bytes().all(|b| b.is_ascii_digit());
        if !is_name || !entry.path().is_dir() {
            continue;
        }
        if let Ok(iteration) = name.parse::<u64>() {
            found.push((iteration, entry.path()));
        }
    }
    found.sort();
    Ok(found)
}

/// The throughput of Decision 9 from the lines of iterations 1 to `checkpoint` of the log `path`;
/// later lines, of a run resumed after the checkpoint, are not read.
fn training(path: &Path, checkpoint: u64) -> anyhow::Result<Training> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut lines = text.lines();
    let (mut all_seconds, mut collect_seconds, mut env_steps) = (0.0, 0.0, 0);
    for iteration in 1..=checkpoint {
        let Some(line) = lines.next() else {
            bail!(
                "{} ends before iteration {iteration} of checkpoint {checkpoint}",
                path.display()
            );
        };
        let entry: LogLine = serde_json::from_str(line)
            .with_context(|| format!("line {iteration} of {} is not valid", path.display()))?;
        ensure!(
            entry.iteration == iteration,
            "line {iteration} of {} is of iteration {}",
            path.display(),
            entry.iteration
        );
        all_seconds += entry.collect_seconds + entry.learn_seconds;
        collect_seconds += entry.collect_seconds;
        env_steps = entry.env_steps;
    }
    let rate = |seconds: f64| -> anyhow::Result<f64> {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a rate; steps beyond 2^53 lose only digits far below the measurement's"
        )]
        let value = env_steps as f64 / seconds;
        ensure!(
            value.is_finite() && seconds > 0.0,
            "the seconds in {} up to checkpoint {checkpoint} give no rate",
            path.display()
        );
        Ok(value)
    };
    Ok(Training {
        env_steps,
        steps_per_second: rate(all_seconds)?,
        collect_steps_per_second: rate(collect_seconds)?,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use motion_tasks::standing::settings::Settings;

    use super::super::checkpoints::newest_or_named;
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// `read` as `motion eval standing` calls it.
    fn read(
        run: &Path,
        checkpoint: Option<u64>,
        task: &str,
    ) -> anyhow::Result<RunFolder<Settings>> {
        super::read(
            run,
            task,
            Settings::from_training_config,
            |folder, found| newest_or_named(folder, found, checkpoint),
        )
    }

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/standing-run")
    }

    fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                copy_dir(&entry.path(), &target)?;
            } else {
                fs::copy(entry.path(), target)?;
            }
        }
        Ok(())
    }

    /// A copy of the fixture in a temporary folder.
    fn copy() -> Result<(tempfile::TempDir, PathBuf), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let run = root.path().join("run");
        copy_dir(&fixture(), &run)?;
        Ok((root, run))
    }

    /// The throughput of the first `upto` lines of the fixture's log, summed here.
    fn by_hand(upto: u64) -> Result<Training, Box<dyn std::error::Error>> {
        let text = fs::read_to_string(fixture().join(LOG))?;
        let (mut all, mut collect, mut steps) = (0.0, 0.0, 0);
        for line in text.lines() {
            let value: serde_json::Value = serde_json::from_str(line)?;
            if value["iteration"].as_u64().ok_or("iteration")? > upto {
                continue;
            }
            let collected = value["collect_seconds"].as_f64().ok_or("collect")?;
            all += collected + value["learn_seconds"].as_f64().ok_or("learn")?;
            collect += collected;
            steps = value["env_steps"].as_u64().ok_or("env_steps")?;
        }
        #[expect(clippy::cast_precision_loss, reason = "small test numbers")]
        let steps_f = steps as f64;
        Ok(Training {
            env_steps: steps,
            steps_per_second: steps_f / all,
            collect_steps_per_second: steps_f / collect,
        })
    }

    fn assert_close(found: Training, expected: Training) {
        assert_eq!(found.env_steps, expected.env_steps);
        for (a, b) in [
            (found.steps_per_second, expected.steps_per_second),
            (
                found.collect_steps_per_second,
                expected.collect_steps_per_second,
            ),
        ] {
            assert!((a - b).abs() <= 1e-9 * b.abs(), "{a} is not {b}");
        }
    }

    // AC: MP-09.3
    #[test]
    fn the_newest_checkpoint_or_the_named_one() -> TestResult {
        let newest = read(&fixture(), None, "standing")?;
        assert_eq!(newest.checkpoint.0, 4);
        assert!(newest.checkpoint.1.ends_with("000004"));
        assert_eq!((newest.num_envs, newest.torch_threads), (8, 1));
        assert_eq!(newest.device, "cpu");
        assert!((newest.settings.episode_seconds - 2.0).abs() < 1e-12);
        let named = read(&fixture(), Some(2), "standing")?;
        assert_eq!(named.checkpoint.0, 2);
        assert!(named.checkpoint.1.ends_with("000002"));
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn a_missing_checkpoint_is_refused_by_name() {
        let error = read(&fixture(), Some(3), "standing").expect_err("no checkpoint 3");
        let text = format!("{error:#}");
        assert!(
            text.contains("iteration 3") && text.contains("2, 4"),
            "{text}"
        );
    }

    /// A copy of the fixture whose checkpoints folder is empty: a run that saved none yet.
    fn without_checkpoints() -> Result<(tempfile::TempDir, PathBuf), Box<dyn std::error::Error>> {
        let (root, run) = copy()?;
        fs::remove_dir_all(run.join(CHECKPOINTS))?;
        fs::create_dir(run.join(CHECKPOINTS))?;
        Ok((root, run))
    }

    // AC: MP-09.3
    #[test]
    fn a_named_checkpoint_of_a_run_without_any_is_refused_by_name() -> TestResult {
        let (_root, run) = without_checkpoints()?;
        let error = read(&run, Some(7), "standing").expect_err("no checkpoint at all");
        let folder = run.join(CHECKPOINTS);
        assert_eq!(
            format!("{error:#}"),
            format!(
                "there is no checkpoint of iteration 7 in {}; there are: none",
                folder.display()
            )
        );
        let error = read(&run, None, "standing").expect_err("no checkpoint at all");
        assert_eq!(
            format!("{error:#}"),
            format!("{} holds no checkpoint", folder.display())
        );
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn a_run_of_another_task_is_refused() -> TestResult {
        let error = read(&fixture(), None, "other").expect_err("a run of standing");
        assert!(format!("{error:#}").contains("\"other\""), "{error:#}");
        let (_root, run) = copy()?;
        let config = fs::read_to_string(run.join(CONFIG))?;
        let edited = config.replace("task = \"standing\"", "task = \"other\"");
        assert_ne!(edited, config);
        fs::write(run.join(CONFIG), edited)?;
        let error = read(&run, None, "standing").expect_err("a run of other");
        assert!(format!("{error:#}").contains("\"other\""), "{error:#}");
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn the_throughput_is_that_of_the_log_up_to_the_checkpoint() -> TestResult {
        assert_close(read(&fixture(), None, "standing")?.training, by_hand(4)?);
        assert_close(read(&fixture(), Some(2), "standing")?.training, by_hand(2)?);
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn lines_after_the_checkpoint_change_nothing() -> TestResult {
        let (_root, run) = copy()?;
        let mut log = fs::read_to_string(run.join(LOG))?;
        log.push_str(
            "{\"iteration\": 5, \"env_steps\": 960, \"collect_seconds\": 100.0, \
             \"learn_seconds\": 100.0}\n",
        );
        fs::write(run.join(LOG), log)?;
        assert_close(read(&run, Some(4), "standing")?.training, by_hand(4)?);
        assert_close(read(&run, Some(2), "standing")?.training, by_hand(2)?);
        Ok(())
    }

    #[test]
    fn a_log_that_ends_before_the_checkpoint_is_refused() -> TestResult {
        let (_root, run) = copy()?;
        let log = fs::read_to_string(run.join(LOG))?;
        let first: Vec<&str> = log.lines().take(3).collect();
        fs::write(run.join(LOG), first.join("\n") + "\n")?;
        let error = read(&run, None, "standing").expect_err("no line 4");
        assert!(format!("{error:#}").contains("iteration 4"), "{error:#}");
        Ok(())
    }
}
