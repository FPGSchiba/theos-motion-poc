//! The `python` check: `ruff format --check`, `ruff check` and `pytest` through uv, then two rules
//! that ruff does not have (`docs/gate.md` §1).
//!
//! - `commands`: the three uv commands. ruff and pytest are pinned by `uv.lock`.
//! - `reasons`: a suppression comment, a `skip` or an `xfail` says why it is there;
//!   `suppressions` recognises the comments.
//! - `config`: ruff is configured in the root `pyproject.toml` and nowhere else.
//!
//! Every step runs, whatever the ones before it found. Findings name the file and the line and
//! never repeat the text of the repository, because the CI runner reads commands from output.

use std::io::Write;
use std::path::Path;

use crate::Result;
use crate::ci::CiEvent;
use crate::process::{Program, run_program_in};
use crate::verdict::{Check, Verdict};

mod commands;
mod config;
mod reasons;
mod suppressions;

/// Runs the check on the repository at `root`. Whether a change needs it at all is decided by
/// the gate ([`crate::scope`]), not here.
///
/// # Errors
///
/// Fails when the files of the repository cannot be listed or read. A uv that cannot be started
/// is a finding.
pub fn run(root: &Path, _ci: Option<&CiEvent>, _out: &mut dyn Write) -> Result<Verdict> {
    check_with(root, |program| run_program_in(root, program))
}

/// [`run`] with the runner of the commands given, so a test needs no uv.
fn check_with(root: &Path, run: impl FnMut(&Program) -> Result<bool>) -> Result<Verdict> {
    let mut findings = commands::findings(run)?;
    findings.extend(reasons::findings(root)?);
    findings.extend(config::findings(root)?);
    Ok(Verdict::with(Check::Python, findings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    /// A project with one finding for each of the two rules.
    fn project() -> TestResult<tempfile::TempDir> {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("a.py"), "import os  # noqa: F401\n")?;
        fs::write(dir.path().join("ruff.toml"), "")?;
        Ok(dir)
    }

    // AC: MP-00.7
    #[test]
    fn a_failing_command_stops_neither_the_others_nor_the_rules() -> TestResult {
        let dir = project()?;
        for (failing, name) in ["ruff format", "ruff check", "pytest"].iter().enumerate() {
            let mut ran = 0;
            let verdict = check_with(dir.path(), |_| {
                ran += 1;
                Ok(ran != failing + 1)
            })?;
            assert_eq!(ran, 3, "{name}");
            assert_eq!(verdict.check, Check::Python);
            let [command, reason, config] = verdict.findings.as_slice() else {
                return Err(format!("{name}: {:?}", verdict.findings).into());
            };
            assert!(command.message.contains(name), "{}", command.message);
            assert_eq!(reason.file.as_deref(), Some("a.py"));
            assert_eq!(config.file.as_deref(), Some("ruff.toml"));
        }
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn a_clean_project_whose_commands_succeed_passes() -> TestResult {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("a.py"), "x = 1\n")?;
        let verdict = check_with(dir.path(), |_| Ok(true))?;
        assert_eq!(verdict, Verdict::pass(Check::Python));
        Ok(())
    }
}
