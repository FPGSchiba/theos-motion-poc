//! The commands of `motion`.
//!
//! A command is one file `commands/<name>.rs` with its `Args` struct and
//! `pub fn run(args: Args) -> anyhow::Result<()>`, one line in [`Command`] and one match arm in
//! [`Command::run`].

mod bench;

use clap::Subcommand;

/// What `motion` can do.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Time a step of the simulation with several dolls and write a results file.
    Bench(bench::Args),
}

impl Command {
    /// Runs the command.
    ///
    /// # Errors
    /// Whatever the command reports; `main` prints it and exits with 1.
    pub fn run(self) -> anyhow::Result<()> {
        match self {
            Self::Bench(args) => bench::run(&args),
        }
    }
}
