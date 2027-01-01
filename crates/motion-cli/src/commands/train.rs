//! `motion train <task>`: starts the trainer of P06 (`uv run --locked motion-train …`) as a child
//! process and stops its whole process tree on Ctrl+C or an error.

mod child;

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, bail};
use clap::Args as ClapArgs;

use child::Ended;

/// One line per task: name and default config, relative to the root of the repository.
pub const TASKS: &[(&str, &str)] = &[
    ("standing", "configs/standing.toml"),
    ("imitation", "configs/imitation.toml"),
    ("strike", "configs/strike.toml"),
];

/// The program started; the rest of the command line is [`child_args`]. A test starts a stand-in.
const PROGRAM: &str = "uv";

/// The exit code after Ctrl+C, once the tree is stopped (128 + SIGINT, as shells report it).
const INTERRUPTED: u8 = 130;

/// The arguments of `motion train`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The task to train, for example `standing`.
    task: String,
    /// The config of a new run, instead of the task's default config.
    #[arg(long)]
    config: Option<PathBuf>,
    /// The run folder to go on with, instead of starting a new run.
    #[arg(long, conflicts_with = "config")]
    resume: Option<PathBuf>,
    /// With `--resume`: train up to this many iterations in all.
    #[arg(long, requires = "resume")]
    iterations: Option<u64>,
    /// Use the CUDA build of `PyTorch`; the device is still the config's `device` key.
    #[arg(long)]
    cuda: bool,
}

/// Starts the trainer and waits for it; the exit code is the trainer's.
///
/// Run it from the root of the repository: the default configs and `runs/` are relative to the
/// current folder.
///
/// # Errors
/// An unknown task, a Ctrl+C handler that cannot be set, or a trainer that cannot be started or
/// waited for.
pub fn run(args: &Args) -> anyhow::Result<ExitCode> {
    let child_args = child_args(args)?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    ctrlc::set_handler(move || flag.store(true, std::sync::atomic::Ordering::SeqCst))
        .context("cannot set the Ctrl+C handler")?;
    let shown: Vec<_> = child_args.iter().map(|arg| arg.to_string_lossy()).collect();
    tracing::info!("starting {PROGRAM} {}", shown.join(" "));
    let ended = child::run(OsStr::new(PROGRAM), &child_args, &stop)?;
    match &ended {
        Ended::Exited(status) => tracing::info!("the trainer ended: {status}"),
        Ended::Stopped => {
            tracing::info!("stopped by Ctrl+C; the trainer and its processes are ended");
        }
    }
    Ok(exit_code(&ended))
}

/// The exit code of `motion train` (Decision 6): the child's; 1 for a child ended by a signal or
/// with a code beyond 0..=255; 130 after Ctrl+C.
fn exit_code(ended: &Ended) -> ExitCode {
    match ended {
        Ended::Exited(status) => status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from),
        Ended::Stopped => ExitCode::from(INTERRUPTED),
    }
}

/// The arguments after `uv`: `run --locked [--no-group cpu --group cuda] motion-train <config>` or
/// `… motion-train --resume <run> [--iterations N]`.
fn child_args(args: &Args) -> anyhow::Result<Vec<OsString>> {
    let Some(&(_, default_config)) = TASKS.iter().find(|(name, _)| *name == args.task) else {
        let known: Vec<_> = TASKS.iter().map(|(name, _)| *name).collect();
        bail!(
            "unknown task {:?}; the known tasks are: {}",
            args.task,
            known.join(", ")
        );
    };
    let mut out: Vec<OsString> = vec!["run".into(), "--locked".into()];
    if args.cuda {
        out.extend(["--no-group", "cpu", "--group", "cuda"].map(OsString::from));
    }
    out.push("motion-train".into());
    if let Some(run) = &args.resume {
        out.push("--resume".into());
        out.push(run.into());
        if let Some(iterations) = args.iterations {
            out.push("--iterations".into());
            out.push(iterations.to_string().into());
        }
    } else {
        let config = args
            .config
            .clone()
            .unwrap_or_else(|| PathBuf::from(default_config));
        out.push(config.into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Debug, Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    fn args_of(line: &[&str]) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let cli = Cli::try_parse_from(std::iter::once("train").chain(line.iter().copied()))?;
        Ok(child_args(&cli.args)?
            .into_iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect())
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    // AC: MP-09.3
    #[test]
    fn standing_runs_its_default_config() -> TestResult {
        assert_eq!(
            args_of(&["standing"])?,
            ["run", "--locked", "motion-train", "configs/standing.toml"]
        );
        Ok(())
    }

    // AC: MP-10.3
    #[test]
    fn imitation_runs_its_default_config() -> TestResult {
        assert_eq!(
            args_of(&["imitation"])?,
            ["run", "--locked", "motion-train", "configs/imitation.toml"]
        );
        Ok(())
    }

    // AC: MP-12.2
    #[test]
    fn strike_runs_its_default_config() -> TestResult {
        assert_eq!(
            args_of(&["strike"])?,
            ["run", "--locked", "motion-train", "configs/strike.toml"]
        );
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn config_replaces_the_default() -> TestResult {
        assert_eq!(
            args_of(&["standing", "--config", "x.toml"])?,
            ["run", "--locked", "motion-train", "x.toml"]
        );
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn resume_passes_the_run_and_the_iterations() -> TestResult {
        assert_eq!(
            args_of(&["standing", "--resume", "runs/a", "--iterations", "400"])?,
            [
                "run",
                "--locked",
                "motion-train",
                "--resume",
                "runs/a",
                "--iterations",
                "400"
            ]
        );
        assert_eq!(
            args_of(&["standing", "--resume", "runs/a"])?,
            ["run", "--locked", "motion-train", "--resume", "runs/a"]
        );
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn cuda_switches_the_groups_after_locked() -> TestResult {
        assert_eq!(
            args_of(&["standing", "--cuda"])?,
            [
                "run",
                "--locked",
                "--no-group",
                "cpu",
                "--group",
                "cuda",
                "motion-train",
                "configs/standing.toml"
            ]
        );
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn an_unknown_task_lists_the_known_ones() {
        let error = args_of(&["walking"]).err().map(|e| e.to_string());
        assert!(
            error.as_deref().is_some_and(|e| e.contains("standing")),
            "{error:?}"
        );
    }

    #[test]
    fn config_and_resume_conflict() {
        assert!(args_of(&["standing", "--config", "x.toml", "--resume", "runs/a"]).is_err());
    }

    /// A status that exited with `code`.
    #[cfg(unix)]
    fn exited(code: u8) -> Ended {
        use std::os::unix::process::ExitStatusExt;
        Ended::Exited(std::process::ExitStatus::from_raw(i32::from(code) << 8))
    }

    /// A status that exited with `code`.
    #[cfg(windows)]
    fn exited(code: u8) -> Ended {
        use std::os::windows::process::ExitStatusExt;
        Ended::Exited(std::process::ExitStatus::from_raw(u32::from(code)))
    }

    #[test]
    fn the_exit_code_is_the_childs_and_130_after_a_stop() {
        assert_eq!(exit_code(&exited(0)), ExitCode::SUCCESS);
        assert_eq!(exit_code(&exited(3)), ExitCode::from(3));
        assert_eq!(exit_code(&Ended::Stopped), ExitCode::from(130));
    }

    /// Killed by SIGKILL: no code at all.
    #[cfg(unix)]
    #[test]
    fn a_child_ended_by_a_signal_gives_one() {
        use std::os::unix::process::ExitStatusExt;
        let killed = Ended::Exited(std::process::ExitStatus::from_raw(9));
        assert_eq!(exit_code(&killed), ExitCode::FAILURE);
    }

    /// `STATUS_CONTROL_C_EXIT`, a code beyond 0..=255.
    #[cfg(windows)]
    #[test]
    fn a_code_beyond_a_byte_gives_one() {
        use std::os::windows::process::ExitStatusExt;
        let interrupted = Ended::Exited(std::process::ExitStatus::from_raw(0xC000_013A));
        assert_eq!(exit_code(&interrupted), ExitCode::FAILURE);
    }
}
