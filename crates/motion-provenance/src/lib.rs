//! Where a result came from: the command line, the git commit and the machine.
//!
//! These fill the `command`, `commit`, `dirty` and `machine` keys of a results file
//! (`motion_formats::results`). [`collect`] takes the arguments and the repository as input, so a
//! caller that is not the `motion` binary, such as a Python extension, passes its own.
//! [`of_process`] uses the arguments and the current folder of the running process.

mod error;
mod git;
mod machine;

use std::path::Path;

use motion_formats::results::Machine;

pub use error::ProvenanceError;
pub use git::{Commit, commit};
pub use machine::machine;

/// The provenance of one run: what to write into a results file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    /// The command line, see [`command_line`].
    pub command: String,
    /// The full git commit of the repository.
    pub commit: String,
    /// Whether tracked files had changes at that commit.
    pub dirty: bool,
    /// The machine the run is made on.
    pub machine: Machine,
}

/// Collects the provenance of a run of `args` in the repository at `repo`.
///
/// # Errors
/// [`ProvenanceError`] when git is missing or `repo` has no commit, or the machine cannot be read.
pub fn collect(
    args: impl IntoIterator<Item = impl AsRef<str>>,
    repo: &Path,
) -> Result<Provenance, ProvenanceError> {
    let found = commit(repo)?;
    Ok(Provenance {
        command: command_line(args),
        commit: found.hash,
        dirty: found.dirty,
        machine: machine()?,
    })
}

/// Collects the provenance of the running process: its arguments (not valid UTF-8 is replaced)
/// and the repository of the current folder.
///
/// # Errors
/// [`ProvenanceError::CurrentFolder`] when the current folder is unknown, otherwise as
/// [`collect`].
pub fn of_process() -> Result<Provenance, ProvenanceError> {
    let folder = std::env::current_dir().map_err(ProvenanceError::CurrentFolder)?;
    let args = std::env::args_os().map(|arg| arg.to_string_lossy().into_owned());
    collect(args, &folder)
}

/// Joins arguments with spaces into a command line.
///
/// An argument that is empty or holds white space or `"` is put in double quotes, a quote written
/// as `\"`. The first argument, the program, is reduced to its file name without `.exe`, so the
/// results of two machines read alike and hold no home folder.
pub fn command_line(args: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let mut parts = Vec::new();
    for (index, arg) in args.into_iter().enumerate() {
        let arg = arg.as_ref();
        parts.push(if index == 0 {
            quote(&program_name(arg))
        } else {
            quote(arg)
        });
    }
    parts.join(" ")
}

/// The file name of a program path, without `.exe` in any case; both kinds of separator count.
fn program_name(program: &str) -> String {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    // `get` returns `None` inside a UTF-8 character, so no slice can panic.
    let stem_len = name.len().saturating_sub(".exe".len());
    match (name.get(..stem_len), name.get(stem_len..)) {
        (Some(stem), Some(suffix)) if suffix.eq_ignore_ascii_case(".exe") => stem.to_owned(),
        _ => name.to_owned(),
    }
}

fn quote(arg: &str) -> String {
    if arg.is_empty() || arg.contains(|c: char| c.is_whitespace() || c == '"') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_owned()
    }
}
