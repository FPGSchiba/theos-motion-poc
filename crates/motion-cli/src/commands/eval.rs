//! `motion eval <task>`: plays a trained checkpoint on its task in Rust and writes the results
//! file of the task's question (spec §5.8 and §5.9).
//!
//! A task is one subcommand with its own options (`eval/<task>.rs`), because the options differ.
//! What the tasks share: reading a run folder, generic over the task's settings (`run_folder.rs`),
//! the rules that pick a checkpoint (`checkpoints.rs`), the loop that plays a policy (`play.rs`), the
//! training values of the results file (`training.rs`) and the file itself (`results_text`). What only
//! the tasks that follow clips share is in `tracked.rs`.

mod checkpoints;
mod imitation;
mod play;
mod run_folder;
mod standing;
mod strike;
mod tracked;
mod training;

use std::path::Path;

use anyhow::{Context, bail};
use clap::{Args as ClapArgs, Subcommand};
use motion_formats::body::{self, Body};
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Measure, Physics, Question, Results};
use motion_formats::{FormatName, FormatVersion};
use motion_provenance::Provenance;

/// The tasks `motion eval` can play.
pub const TASKS: &[&str] = &["imitation", "standing", "strike"];

/// The arguments of `motion eval`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    #[command(subcommand)]
    task: Task,
}

/// The tasks to evaluate.
#[derive(Debug, Subcommand)]
enum Task {
    /// Play a checkpoint of the imitation task and P08's best setting, and write the results file
    /// of R3.
    Imitation(imitation::Args),
    /// Play a checkpoint of the standing task and write the results file of R2.
    Standing(standing::Args),
    /// Play a checkpoint of the strike task and P08's best setting on the same 100 strikes, and write
    /// the results file of R4.
    Strike(strike::Args),
    /// Any other word is no task: `run` refuses it and names the known ones.
    #[command(external_subcommand)]
    Other(Vec<String>),
}

/// Runs the subcommand of the task.
///
/// Run it from the root of the repository: what a task reads besides its run folder, such as the
/// body file of the run's settings, is relative to the current folder.
///
/// # Errors
/// An unknown task, or what the task reports.
pub fn run(args: &Args) -> anyhow::Result<()> {
    match &args.task {
        Task::Imitation(args) => imitation::run(args),
        Task::Standing(args) => standing::run(args),
        Task::Strike(args) => strike::run(args),
        Task::Other(words) => {
            let task = words.first().map_or("", String::as_str);
            bail!(
                "unknown task {task:?}; the known tasks are: {}",
                TASKS.join(", ")
            )
        }
    }
}

/// Reads the body file `path`, relative to the current folder.
fn read_body(path: &str) -> anyhow::Result<Body> {
    let path = Path::new(path);
    let text = std::fs::read_to_string(path).with_context(|| {
        format!(
            "cannot read the body {}; run from the root of the checkout",
            path.display()
        )
    })?;
    body::load(&text).with_context(|| format!("the body {} is not valid", path.display()))
}

/// The text of the results file that answers `question`.
fn results_text(
    question: Question,
    provenance: Provenance,
    physics: PhysicsSettings,
    seeds: Vec<u64>,
    values: Vec<Measure>,
) -> anyhow::Result<String> {
    let results = Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question: Some(question),
        command: provenance.command,
        commit: provenance.commit,
        dirty: provenance.dirty,
        machine: provenance.machine,
        physics: Physics::Rapier(physics),
        seeds,
        values,
    };
    results::save(&results).context("the results are not valid")
}
