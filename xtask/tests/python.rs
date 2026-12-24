//! The `python` check with the real uv, ruff and pytest. The tests need uv and, the first time, the
//! network, so they only run on request:
//! `cargo nextest run -p xtask --run-ignored only`.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The fixture `name` in a temporary folder with the project file, the lock and the Python version
/// of this repository, so the real pins and settings are tested. The folder is a git repository,
/// because git's list of files leaves out the `.venv` that uv creates.
fn project(name: &str) -> TestResult<tempfile::TempDir> {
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
    Ok(dir)
}

/// The messages of the check for the project at `root`.
fn messages(root: &Path) -> TestResult<Vec<String>> {
    let verdict = xtask::checks::python::run(root)?;
    Ok(verdict
        .findings
        .into_iter()
        .map(|finding| finding.message)
        .collect())
}

/// Asserts that exactly the command `command` fails for the fixture `name`.
fn assert_only_fails(name: &str, command: &str) -> TestResult {
    let messages = messages(project(name)?.path())?;
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains(command), "{messages:?}");
    Ok(())
}

// AC: MP-00.7
#[test]
#[ignore = "needs uv and network"]
fn a_clean_project_passes() -> TestResult {
    assert_eq!(messages(project("clean")?.path())?, Vec::<String>::new());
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

/// Whether a plain `uv run pytest` passes in the project at `root`, with the settings of its
/// `pyproject.toml` only.
fn plain_pytest_passes(root: &Path) -> TestResult<bool> {
    let output = Command::new("uv")
        .args(["run", "--locked", "pytest"])
        .current_dir(root)
        .output()?;
    Ok(output.status.success())
}

// AC: MP-00.7
#[test]
#[ignore = "needs uv and network"]
fn test_files_with_the_same_name_in_two_folders_pass() -> TestResult {
    let dir = project("clean")?;
    let tests = dir.path().join("tests");
    for folder in ["bridge", "trainer"] {
        fs::create_dir(tests.join(folder))?;
        fs::copy(
            tests.join("test_sum.py"),
            tests.join(folder).join("test_same_name.py"),
        )?;
    }
    assert_eq!(messages(dir.path())?, Vec::<String>::new());
    assert!(plain_pytest_passes(dir.path())?, "a plain `uv run pytest`");
    Ok(())
}

// AC: MP-00.7
#[test]
#[ignore = "needs uv and network"]
fn notebooks_and_code_in_markdown_are_not_checked() -> TestResult {
    // A change to one of these files alone does not run the check, so it must not fail it.
    let dir = project("clean")?;
    fs::write(
        dir.path().join("notes.md"),
        "# Notes\n\n```python\nx = f( 1 )\n```\n",
    )?;
    fs::write(
        dir.path().join("probe.ipynb"),
        r#"{"cells": [{"cell_type": "code", "execution_count": null, "id": "a", "metadata": {},
            "outputs": [], "source": ["import os\n", "x = f( 1 )"]}],
            "metadata": {}, "nbformat": 4, "nbformat_minor": 5}"#,
    )?;
    assert_eq!(messages(dir.path())?, Vec::<String>::new());
    Ok(())
}
