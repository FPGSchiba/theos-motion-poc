//! The errors of this crate.

use std::path::PathBuf;

/// Why the provenance of a run could not be collected.
#[derive(Debug, thiserror::Error)]
pub enum ProvenanceError {
    /// The `git` program could not be started.
    #[error("cannot run git: {0}")]
    NoGit(#[source] std::io::Error),
    /// The folder is not inside a git repository.
    #[error("{} is not a git repository", .folder.display())]
    NotARepository {
        /// The folder that was asked.
        folder: PathBuf,
    },
    /// Git ran and failed, such as in a repository without a commit.
    #[error("git failed: {message}")]
    Git {
        /// What git printed, or how it ended.
        message: String,
    },
    /// The current folder of the process is unknown.
    #[error("cannot find the current folder: {0}")]
    CurrentFolder(#[source] std::io::Error),
    /// The number of cores of the machine is unknown.
    #[error("cannot count the cores of the machine: {0}")]
    Cores(#[source] std::io::Error),
}
