//! The uv commands of the `python` check.

use crate::process::Program;
use crate::verdict::Finding;
use crate::{Error, Result};

/// The program that runs ruff and pytest at the versions of `uv.lock`.
const UV: &str = "uv";

/// The commands, in order. `-o addopts=` keeps `pyproject.toml` from deselecting tests, so the
/// import mode of its `addopts`, which lets two folders have a test file of the same name, is
/// repeated here.
fn commands() -> [Program; 3] {
    let steps: [&[&str]; 3] = [
        &["ruff", "format", "--check"],
        &["ruff", "check"],
        &[
            "pytest",
            "-o",
            "addopts=",
            "--import-mode=importlib",
            "--strict-markers",
            "--strict-config",
        ],
    ];
    steps.map(|step| Program {
        program: UV.to_owned(),
        args: ["run", "--locked"]
            .iter()
            .chain(step)
            .map(|arg| (*arg).to_owned())
            .collect(),
    })
}

/// Runs every command with `run`, even after one has failed. One that fails is a finding that
/// names it. A uv that cannot be started is one finding, because it stops all of them alike.
///
/// # Errors
///
/// Any error of `run` but a program that did not start.
pub(super) fn findings(mut run: impl FnMut(&Program) -> Result<bool>) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for command in commands() {
        match run(&command) {
            Ok(true) => {}
            Ok(false) => findings.push(Finding::new(format!(
                "`{}` failed; its output is above",
                describe(&command)
            ))),
            Err(Error::Command {
                status: None,
                stderr,
                ..
            }) => {
                findings.push(Finding::new(format!(
                    "uv could not be started, so ruff and pytest did not run ({stderr}); \
                     `cargo xtask tools` says which version to install"
                )));
                break;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(findings)
}

/// The command as a person would type it.
fn describe(command: &Program) -> String {
    format!("{} {}", command.program, command.args.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start_error() -> Error {
        Error::Command {
            program: UV.to_owned(),
            args: Vec::new(),
            status: None,
            stderr: "no such file".to_owned(),
        }
    }

    // AC: MP-00.7, MP-00.3
    #[test]
    fn the_commands_are_those_of_the_spec() {
        let lines = commands().map(|command| describe(&command));
        assert_eq!(
            lines,
            [
                "uv run --locked ruff format --check",
                "uv run --locked ruff check",
                "uv run --locked pytest -o addopts= --import-mode=importlib --strict-markers \
                 --strict-config",
            ]
        );
    }

    #[test]
    fn a_failed_command_is_a_finding_that_names_it() -> Result<()> {
        let found = findings(|command| Ok(command.args != commands()[1].args))?;
        assert_eq!(
            found,
            [Finding::new(
                "`uv run --locked ruff check` failed; its output is above"
            )]
        );
        Ok(())
    }

    #[test]
    fn a_uv_that_cannot_be_started_is_one_finding() -> Result<()> {
        let mut tries = 0;
        let found = findings(|_| {
            tries += 1;
            Err(start_error())
        })?;
        assert_eq!(tries, 1, "the other commands need the same program");
        let [finding] = found.as_slice() else {
            panic!("expected one finding: {found:?}");
        };
        assert!(
            finding.message.starts_with("uv could not be started"),
            "{}",
            finding.message
        );
        assert!(
            finding.message.contains("cargo xtask tools"),
            "{}",
            finding.message
        );
        Ok(())
    }

    #[test]
    fn another_error_stays_an_error() {
        let result = findings(|_| {
            Err(Error::Missing {
                what: "x".to_owned(),
            })
        });
        assert!(matches!(result, Err(Error::Missing { .. })), "{result:?}");
    }
}
