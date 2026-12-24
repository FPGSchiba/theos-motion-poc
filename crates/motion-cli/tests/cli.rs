//! The `motion` binary: help, version and the refusal of what it does not know.

use std::process::{Command, Output};

type TestResult = Result<(), std::io::Error>;

fn motion(args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_motion"))
        .args(args)
        .output()
}

#[test]
fn help_names_the_command() -> TestResult {
    let output = motion(&["--help"])?;
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("motion"));
    Ok(())
}

#[test]
fn version_succeeds() -> TestResult {
    let output = motion(&["--version"])?;
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("motion "));
    Ok(())
}

#[test]
fn no_argument_is_a_usage_error() -> TestResult {
    assert_eq!(motion(&[])?.status.code(), Some(2));
    Ok(())
}

#[test]
fn an_unknown_command_is_a_usage_error() -> TestResult {
    assert_eq!(motion(&["no-such-command"])?.status.code(), Some(2));
    Ok(())
}
