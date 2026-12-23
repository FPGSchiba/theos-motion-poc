//! How `cargo xtask` tells a person that a check could not run: one line on stderr, exit code 2.

use std::error::Error;
use std::process::{Command, Output};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// Runs xtask outside GitHub Actions with `args`, unless `configure` says otherwise.
fn xtask(args: &[&str], configure: impl FnOnce(&mut Command)) -> TestResult<Output> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command
        .args(args)
        .env_remove("GITHUB_ACTIONS")
        .env_remove("GITHUB_EVENT_NAME")
        .env_remove("GITHUB_EVENT_PATH");
    configure(&mut command);
    Ok(command.output()?)
}

#[test]
fn an_io_error_says_what_the_system_said_once() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("no-such-root");
    let root = root.to_str().ok_or("temporary path is not UTF-8")?;
    let output = xtask(&["--root", root, "tools", "--print-install-spec"], |_| {})?;
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr)?;
    assert!(stderr.starts_with("error: "), "{stderr}");
    assert!(stderr.contains("tools.toml"), "{stderr}");
    // The message of `Error::Io` has the text of the operating system in it, and the source
    // of the error is that same text, so a printout of the whole chain says it twice.
    assert_eq!(stderr.matches("(os error").count(), 1, "{stderr}");
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    Ok(())
}

#[test]
fn an_error_with_a_context_keeps_the_context_and_the_cause() -> TestResult {
    let output = xtask(&["lints"], |command| {
        command.env("GITHUB_ACTIONS", "true");
    })?;
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr)?;
    assert_eq!(
        stderr.trim_end(),
        "error: cannot read the GitHub Actions event: missing environment variable \
         GITHUB_EVENT_NAME under GitHub Actions"
    );
    Ok(())
}

// AC: MP-00.3
#[test]
fn no_line_of_an_error_can_start_a_workflow_command() -> TestResult {
    // A revision name is text the caller controls, and git's complaint repeats it. The branch is
    // named so that the run reaches git whatever is checked out: CI checks out a detached HEAD.
    let output = xtask(
        &[
            "commit-msg",
            "--branch",
            "phase/P00-foundation-and-gate",
            "--base",
            "no-such\n::error::forged",
        ],
        |_| {},
    )?;
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr)?;
    assert!(stderr.contains("forged"), "{stderr}");
    assert!(stderr.starts_with("error: "), "{stderr}");
    for line in stderr.lines() {
        assert!(!line.starts_with("::"), "{stderr}");
    }
    Ok(())
}

#[test]
fn gate_rejects_names_it_cannot_select() -> TestResult {
    for (flag, name) in [
        ("--only", "approval"),
        ("--skip", "nope"),
        ("--only", "tools"),
    ] {
        let output = xtask(&["gate", flag, name], |_| {})?;
        assert_eq!(output.status.code(), Some(2), "{flag} {name}");
        let stderr = String::from_utf8(output.stderr)?;
        assert!(stderr.contains(name), "{stderr}");
    }
    let output = xtask(&["gate", "--only", "test", "--skip", "fmt"], |_| {})?;
    assert_eq!(output.status.code(), Some(2), "--only and --skip conflict");
    Ok(())
}

// AC: MP-00.3
#[test]
fn the_pins_are_printed_for_the_install_action() -> TestResult {
    let root = env!("CARGO_MANIFEST_DIR");
    let root = std::path::Path::new(root).join("..");
    let root = root.to_str().ok_or("the root is not UTF-8")?;
    let print = |args: &[&str]| -> TestResult<(Option<i32>, String)> {
        let mut all = vec!["--root", root, "tools"];
        all.extend_from_slice(args);
        let output = xtask(&all, |_| {})?;
        Ok((output.status.code(), String::from_utf8(output.stdout)?))
    };
    let pins = xtask::tools::load_pins(std::path::Path::new(root))?;
    let version = |name: &str| -> TestResult<String> {
        Ok(xtask::tools::pin_version(&pins, name)?.to_owned())
    };
    let (nextest, deny) = (version("cargo-nextest")?, version("cargo-deny")?);
    // Every cargo tool, and not uv.
    assert_eq!(
        print(&["--print-install-spec"])?,
        (
            Some(0),
            format!("cargo-nextest@{nextest},cargo-deny@{deny}\n")
        )
    );
    // The tools of the checks of a job, and an empty line when it needs no cargo tool.
    assert_eq!(
        print(&["--print-install-spec", "--for", "test"])?,
        (Some(0), format!("cargo-nextest@{nextest}\n"))
    );
    assert_eq!(
        print(&["--print-install-spec", "--for", "fmt,lints"])?,
        (Some(0), "\n".to_owned())
    );
    assert_eq!(
        print(&["--print-install-spec", "--for", "nope"])?.0,
        Some(2)
    );
    assert_eq!(
        print(&["--print-pin", "uv"])?,
        (Some(0), format!("{}\n", version("uv")?))
    );
    assert_eq!(print(&["--print-pin", "cargo-fuzz"])?.0, Some(2));
    Ok(())
}

// AC: MP-00.8
#[test]
fn pr_watch_help_names_the_interval() -> TestResult {
    let output = xtask(&["pr-watch", "--help"], |_| {})?;
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("--interval"), "{stdout}");
    Ok(())
}

// AC: MP-00.8
#[test]
fn an_interval_below_ten_seconds_is_refused() -> TestResult {
    let output = xtask(&["pr-watch", "7", "--interval", "9"], |_| {})?;
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr)?;
    assert!(stderr.contains("10"), "{stderr}");
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_watch_that_cannot_read_the_required_checks_fails() -> TestResult {
    let dir = tempfile::tempdir()?;
    let root = dir.path().to_str().ok_or("temporary path is not UTF-8")?;
    let output = xtask_without_programs(&["--root", root, "pr-watch", "7"])?;
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.starts_with("cannot watch: "), "{stdout}");
    assert!(stdout.contains("ruleset-main.json"), "{stdout}");
    Ok(())
}

/// Runs xtask with a `PATH` on which neither uv nor git is found.
fn xtask_without_programs(args: &[&str]) -> TestResult<Output> {
    let empty = tempfile::tempdir()?;
    xtask(args, |command| {
        command.env("PATH", empty.path());
    })
}

// AC: MP-00.3, MP-00.7
#[test]
fn a_gate_run_without_uv_fails_in_tools_and_does_not_run_python() -> TestResult {
    // Without git the changed paths are unknown, so the run needs `python` whatever changed.
    let output = xtask_without_programs(&["gate", "--only", "python"])?;
    let stdout = String::from_utf8(output.stdout)?;
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("FAIL  tools"), "{stdout}");
    assert!(stdout.contains("uv is not installed"), "{stdout}");
    assert!(stdout.contains("not run: python"), "{stdout}");
    assert!(!stdout.contains("==> python"), "{stdout}");
    Ok(())
}

// AC: MP-00.7
#[test]
fn the_python_subcommand_without_uv_is_a_finding_and_still_applies_the_rules() -> TestResult {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.py"), "import os  # noqa: F401\n")?;
    let root = dir.path().to_str().ok_or("temporary path is not UTF-8")?;
    let output = xtask_without_programs(&["--root", root, "python"])?;
    let stdout = String::from_utf8(output.stdout)?;
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("uv could not be started"), "{stdout}");
    assert!(stdout.contains("a.py:1"), "{stdout}");
    Ok(())
}
