//! `motion eval <task>`: plays a trained checkpoint on its task in Rust and writes the results
//! file of the task's question (spec §5.8 and §5.9).
//!
//! A task is one subcommand with its own options (`eval/<task>.rs`), because the options differ.
//! What the tasks share: reading a run folder, generic over the task's settings (`run_folder.rs`),
//! the rules that pick a checkpoint (`checkpoints.rs`) and the training values of the results
//! file (`training.rs`).

mod checkpoints;
mod run_folder;
mod standing;
mod training;

use anyhow::bail;
use clap::{Args as ClapArgs, Subcommand};

/// The tasks `motion eval` can play.
pub const TASKS: &[&str] = &["standing"];

/// The arguments of `motion eval`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    #[command(subcommand)]
    task: Task,
}

/// The tasks to evaluate.
#[derive(Debug, Subcommand)]
enum Task {
    /// Play a checkpoint of the standing task and write the results file of R2.
    Standing(standing::Args),
    /// Any other word is no task: `run` refuses it and names the known ones.
    #[command(external_subcommand)]
    Other(Vec<String>),
}

/// Plays the checkpoint and writes the results file, and the episodes with `--record`.
///
/// Run it from the root of the repository: the body file of the run's settings is relative to the
/// current folder.
///
/// # Errors
/// An unknown task, or what the task reports.
pub fn run(args: &Args) -> anyhow::Result<()> {
    match &args.task {
        Task::Standing(args) => standing::run(args),
        Task::Other(words) => {
            let task = words.first().map_or("", String::as_str);
            bail!(
                "unknown task {task:?}; the known tasks are: {}",
                TASKS.join(", ")
            )
        }
    }
}
