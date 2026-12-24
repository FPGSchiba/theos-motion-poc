//! The commands of `motion`.
//!
//! A command is one file `commands/<name>.rs` with its `Args` struct and
//! `pub fn run(args: Args) -> anyhow::Result<()>`, one line in [`Command`] and one match arm in
//! [`Command::run`].

mod measure;
mod replay;

use clap::Subcommand;

/// What `motion` can do.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Measure recorded episodes and write a results file.
    Measure(measure::Args),
    /// Show recorded episodes in the viewer, or save them as a recording.
    Replay(replay::Args),
}

impl Command {
    /// Runs the command.
    ///
    /// # Errors
    /// Whatever the command reports; `main` prints it and exits with 1.
    pub fn run(self) -> anyhow::Result<()> {
        match self {
            Self::Measure(args) => measure::run(args),
            Self::Replay(args) => replay::run(args),
        }
    }
}
