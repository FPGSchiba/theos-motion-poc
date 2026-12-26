//! `motion train`: the refusals that come before any trainer starts.

use std::process::{Command, Output};

type TestResult = Result<(), std::io::Error>;

fn train(args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_motion"))
        .arg("train")
        .args(args)
        .output()
}

// AC: MP-09.3
#[test]
fn an_unknown_task_fails_and_names_the_known_ones() -> TestResult {
    let output = train(&["walking"])?;
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("standing"), "{stderr}");
    Ok(())
}

// AC: MP-09.3
#[test]
fn iterations_without_resume_is_a_usage_error() -> TestResult {
    let output = train(&["standing", "--iterations", "400"])?;
    assert_eq!(output.status.code(), Some(2));
    Ok(())
}
