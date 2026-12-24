//! The commands of `motion`.
//!
//! A command is one file `commands/<name>.rs` with its `Args` struct and
//! `pub fn run(args: Args) -> anyhow::Result<()>`, one line in [`Command`] and one match arm in
//! [`Command::run`].

use clap::Subcommand;

mod replay;

/// What `motion` can do.
#[derive(Debug, Subcommand)]
pub enum Command {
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
            Self::Replay(args) => replay::run(args),
        }
    }
}
