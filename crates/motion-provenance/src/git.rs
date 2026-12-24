//! The commit of a repository, read with the `git` program.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output};

use crate::ProvenanceError;

/// What git prints, with `LC_ALL=C`, outside a repository.
const NOT_A_REPOSITORY: &str = "not a git repository";

/// The commit a repository is at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The full hash of `HEAD`.
    pub hash: String,
    /// Whether tracked files have changes; untracked files do not count.
    pub dirty: bool,
}

/// Reads `HEAD` and the state of the tracked files of the repository at `repo`.
///
/// # Errors
/// [`ProvenanceError::NoGit`] when git cannot be started, [`ProvenanceError::NotARepository`] when
/// `repo` is outside a repository, [`ProvenanceError::Git`] for any other failure of git.
pub fn commit(repo: &Path) -> Result<Commit, ProvenanceError> {
    commit_with("git", repo)
}

/// [`commit`] with the name of the git program, so that a missing program can be tested.
pub(crate) fn commit_with(program: &str, repo: &Path) -> Result<Commit, ProvenanceError> {
    let head = run(program, repo, ["rev-parse", "--verify", "HEAD"])?;
    let hash = String::from_utf8_lossy(&head.stdout).trim().to_owned();
    let status = run(
        program,
        repo,
        ["status", "--porcelain", "--untracked-files=no"],
    )?;
    Ok(Commit {
        hash,
        dirty: !status.stdout.iter().all(u8::is_ascii_whitespace),
    })
}

/// Runs `git -C <repo> <args>` and returns its output when it succeeded.
fn run<const N: usize>(
    program: &str,
    repo: &Path,
    args: [&str; N],
) -> Result<Output, ProvenanceError> {
    let output = Command::new(program)
        .arg("-C")
        .arg(repo)
        .args(args.map(OsStr::new))
        // A git hook sets these, and they would point git at the repository of the hook.
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("LC_ALL", "C")
        .output()
        .map_err(ProvenanceError::NoGit)?;
    if output.status.success() {
        return Ok(output);
    }
    let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if message.contains(NOT_A_REPOSITORY) {
        return Err(ProvenanceError::NotARepository {
            folder: repo.to_path_buf(),
        });
    }
    Err(ProvenanceError::Git {
        message: if message.is_empty() {
            format!("{program} ended with {}", output.status)
        } else {
            message
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_does_not_exist_is_no_git() {
        let result = commit_with("motion-no-such-program", Path::new("."));
        assert!(matches!(result, Err(ProvenanceError::NoGit(_))));
    }
}
