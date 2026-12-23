//! The `python` check with the real uv, ruff and pytest. The tests need uv and, the first time, the
//! network, so they only run on request:
//! `cargo nextest run -p xtask --run-ignored only`.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The messages of the check for the fixture `name`, run in a temporary folder with the project
/// file, the lock and the Python version of this repository, so the real pins are tested. The folder
/// is a git repository, because git's list of files leaves out the `.venv` that uv creates.
fn messages(name: &str) -> TestResult<Vec<String>> {
    let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = xtask.parent().ok_or("xtask has no parent folder")?;
    let dir = tempfile::tempdir()?;
    let init = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(dir.path())
        .status()?;
    assert!(init.success(), "git init failed");
    for file in ["pyproject.toml", "uv.lock", ".python-version"] {
        fs::copy(root.join(file), dir.path().join(file))?;
    }
    fs::create_dir(dir.path().join("tests"))?;
    let test = Path::new("tests").join("test_sum.py");
    let fixture = xtask.join("tests").join("fixtures").join("python");
    fs::copy(fixture.join(name).join(&test), dir.path().join(&test))?;
    let verdict = xtask::checks::python::run(dir.path(), None, &mut Vec::new())?;
    Ok(verdict
        .findings
        .into_iter()
        .map(|finding| finding.message)
        .collect())
}

/// Asserts that exactly the command `command` fails for the fixture `name`.
fn assert_only_fails(name: &str, command: &str) -> TestResult {
    let messages = messages(name)?;
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains(command), "{messages:?}");
    Ok(())
}

// AC: MP-00.7
#[test]
#[ignore = "needs uv and network"]
fn a_clean_project_passes() -> TestResult {
    assert_eq!(messages("clean")?, Vec::<String>::new());
    Ok(())
}

// AC: MP-00.7
#[test]
#[ignore = "needs uv and network"]
fn a_badly_formatted_file_fails_the_format_command() -> TestResult {
    assert_only_fails("bad-format", "ruff format --check")
}

// AC: MP-00.7
#[test]
#[ignore = "needs uv and network"]
fn a_lint_fails_the_lint_command() -> TestResult {
    assert_only_fails("bad-lint", "ruff check")
}

// AC: MP-00.7
#[test]
#[ignore = "needs uv and network"]
fn a_failing_test_fails_pytest() -> TestResult {
    assert_only_fails("failing-test", "pytest")
}
