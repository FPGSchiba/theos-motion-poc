//! The commands of `motion`.
//!
//! A command is one file `commands/<name>.rs` with its `Args` struct and
//! `pub fn run(args: Args) -> anyhow::Result<()>`, one line in [`Command`] and one match arm in
//! [`Command::run`]. A command with an exit code of its own (`train`, which passes on the
//! trainer's) has `pub fn run(args: &Args) -> anyhow::Result<ExitCode>`, and its arm returns that.
//! What a command will write is listed and checked with `commands/outputs.rs`, and written with
//! `commands/files.rs`. Nothing is overwritten, with one exception: `compare` replaces the files of
//! its last run (`commands/compare/replace.rs`).

mod bench;
mod compare;
mod eval;
mod fetch_clips;
mod files;
mod measure;
mod outputs;
mod pgs;
mod recordings;
mod replay;
mod sweep;
mod train;

use std::process::ExitCode;

use clap::Subcommand;

/// What `motion` can do.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Time a step of the simulation with several dolls and write a results file.
    Bench(bench::Args),
    /// Judge the results of R1 to R3, and of R4 when its file is given: write the report, its page,
    /// and recordings that show P08 next to P10.
    ///
    /// Run it from the root of the repository: the results, the recordings and the files it writes
    /// are relative to the current folder. It replaces the files of its last run.
    Compare(Box<compare::Args>),
    /// Play a trained checkpoint on its task and write the results file of the task's question.
    ///
    /// Run it from the root of the repository: the body, the clips and the scenes are relative to
    /// the current folder.
    Eval(eval::Args),
    /// Fetch the motion clips of the clip list into the data folder and record their licences.
    ///
    /// Run it from the root of the repository: every path, also those in the clip list, is
    /// relative to the current folder.
    FetchClips(fetch_clips::Args),
    /// Measure recorded episodes and write a results file.
    Measure(measure::Args),
    /// Show recorded episodes in the viewer, or save them as a recording.
    Replay(replay::Args),
    /// Run the sweep of helper settings, the punches and the fixed scenes and write a results file.
    ///
    /// Run it from the root of the repository: the plan, the scenes and the bodies are relative to
    /// the current folder.
    Sweep(sweep::Args),
    /// Train a task with the trainer (`uv run --locked motion-train …`); the exit code is the
    /// trainer's, 130 after Ctrl+C.
    ///
    /// Run it from the root of the repository: the configs and `runs/` are relative to the
    /// current folder.
    Train(train::Args),
}

impl Command {
    /// Runs the command.
    ///
    /// # Errors
    /// Whatever the command reports; `main` prints it and exits with 1.
    pub fn run(self) -> anyhow::Result<ExitCode> {
        match self {
            Self::Bench(args) => bench::run(args)?,
            Self::Compare(args) => compare::run(&args)?,
            Self::Eval(args) => eval::run(&args)?,
            Self::FetchClips(args) => fetch_clips::run(args)?,
            Self::Measure(args) => measure::run(args)?,
            Self::Replay(args) => replay::run(args)?,
            Self::Sweep(args) => sweep::run(args)?,
            Self::Train(args) => return train::run(&args),
        }
        Ok(ExitCode::SUCCESS)
    }
}
