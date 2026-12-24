//! The commands of `motion`.
//!
//! A command is one file `commands/<name>.rs` with its `Args` struct and
//! `pub fn run(args: Args) -> anyhow::Result<()>`, one line in [`Command`] and one match arm in
//! [`Command::run`].

mod fetch_clips;
mod measure;

use clap::Subcommand;

/// What `motion` can do.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Fetch the motion clips of the clip list into the data folder and record their licences.
    ///
    /// Run it from the root of the repository: every path, also those in the clip list, is
    /// relative to the current folder.
    FetchClips(fetch_clips::Args),
    /// Measure recorded episodes and write a results file.
    Measure(measure::Args),
}

impl Command {
    /// Runs the command.
    ///
    /// # Errors
    /// Whatever the command reports; `main` prints it and exits with 1.
    pub fn run(self) -> anyhow::Result<()> {
        match self {
            Self::FetchClips(args) => fetch_clips::run(args),
            Self::Measure(args) => measure::run(args),
        }
    }
}
