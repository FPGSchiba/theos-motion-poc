//! The `python` check with the real uv, ruff and pytest. The tests need uv and, the first time, the
//! network, so they only run on request:
//! `cargo nextest run -p xtask --run-ignored only`.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The tools whose pins the fixtures need, out of the group `dev`.
const TOOLS: [&str; 2] = ["ruff", "pytest"];

/// A project file that stands alone, with the pins and the settings of ruff and pytest of
/// `manifest`, the project file of this repository. Its other dependencies and its uv workspace
/// stay behind: the members are not in the folder of a fixture.
fn standalone(manifest: &toml::Table) -> TestResult<toml::Table> {
    let pins: Vec<toml::Value> = manifest["dependency-groups"]["dev"]
        .as_array()
        .ok_or("the group `dev` is not a list")?
        .iter()
        .filter(|entry| {
            let name = entry.as_str().and_then(|entry| entry.split("==").next());
            name.is_some_and(|name| TOOLS.contains(&name))
        })
        .cloned()
        .collect();
    assert_eq!(pins.len(), TOOLS.len(), "every tool has a pin: {pins:?}");
    let mut project = toml::toml! {
        name = "fixture"
        version = "0.1.0"
    };
    project.insert(
        "requires-python".to_owned(),
        manifest["project"]["requires-python"].clone(),
    );
    let mut settings = toml::toml! { uv = { package = false } };
    for tool in TOOLS {
        settings.insert(tool.to_owned(), manifest["tool"][tool].clone());
    }
    let groups = toml::Table::from_iter([("dev".to_owned(), toml::Value::Array(pins))]);
    Ok([
        ("project", project),
        ("dependency-groups", groups),
        ("tool", settings),
    ]
    .into_iter()
    .map(|(key, table)| (key.to_owned(), toml::Value::Table(table)))
    .collect())
}

/// Runs `program` in `folder` and fails when it does.
fn run_in(folder: &Path, program: &str, args: &[&str]) -> TestResult {
    let status = Command::new(program)
        .args(args)
        .current_dir(folder)
        .status()?;
    assert!(status.success(), "{program} {args:?} failed");
    Ok(())
}

/// The fixture `name` in a temporary folder with a project of its own ([`standalone`]), so the real
/// pins and settings are tested. The folder is a git repository, because git's list of files leaves
/// out the `.venv` that uv creates.
fn project(name: &str) -> TestResult<tempfile::TempDir> {
    let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = xtask.parent().ok_or("xtask has no parent folder")?;
    let dir = tempfile::tempdir()?;
    run_in(dir.path(), "git", &["init", "--quiet"])?;
    let manifest: toml::Table = fs::read_to_string(root.join("pyproject.toml"))?.parse()?;
    fs::write(
        dir.path().join("pyproject.toml"),
        standalone(&manifest)?.to_string(),
    )?;
    fs::copy(
        root.join(".python-version"),
        dir.path().join(".python-version"),
    )?;
    run_in(dir.path(), "uv", &["lock", "--quiet"])?;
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

#[test]
fn a_project_of_a_fixture_leaves_the_uv_workspace_behind() -> TestResult {
    let manifest = toml::toml! {
        [project]
        requires-python = ">=3.14"

        [dependency-groups]
        dev = ["ruff==1.0.0", "pytest==2.0.0", "member"]

        [tool.uv.workspace]
        members = ["crates/member"]

        [tool.uv.sources]
        member = { workspace = true }

        [tool.ruff]
        line-length = 100

        [tool.pytest.ini_options]
        testpaths = ["tests"]
    };
    let project = standalone(&manifest)?;
    let dev = project["dependency-groups"]["dev"].to_string();
    assert_eq!(dev, r#"["ruff==1.0.0", "pytest==2.0.0"]"#);
    assert_eq!(project["tool"]["uv"].to_string(), "{ package = false }");
    assert_eq!(project["tool"]["ruff"], manifest["tool"]["ruff"]);
    assert_eq!(project["tool"]["pytest"], manifest["tool"]["pytest"]);
    Ok(())
}
