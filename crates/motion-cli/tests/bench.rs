//! `motion bench`: the results file, the refusals and the folders it runs in.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use motion_formats::conditions::ConditionValue;
use motion_formats::results::{self, Physics};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

/// So many steps that measuring them would take many minutes: a refusal must come first.
const ENDLESS: &str = "4000000000";
/// The longest a refusal may take; it is slack for a loaded runner.
const REFUSAL_LIMIT: Duration = Duration::from_secs(60);

/// The root of the repository, where the paths of the contracts start.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `motion bench` in `dir`; git may not look for a repository above `ceiling`.
fn command(dir: &Path, ceiling: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_motion"));
    command
        .arg("bench")
        .args(args)
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", ceiling);
    command
}

fn bench(args: &[&str]) -> std::io::Result<Output> {
    let root = repo_root();
    command(&root, &root, args).output()
}

/// Runs a bench that must refuse its arguments. One that measures instead is stopped at the limit
/// and is an error.
fn refused_bench(args: &[&str]) -> Result<Output, Box<dyn Error>> {
    let root = repo_root();
    let started = Instant::now();
    let mut child = command(&root, &root, args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    while child.try_wait()?.is_none() {
        if started.elapsed() > REFUSAL_LIMIT {
            child.kill()?;
            child.wait()?;
            return Err(format!("{args:?} measured").into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(child.wait_with_output()?)
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

// AC: MP-02.6
#[test]
fn bench_writes_a_results_file() -> TestResult {
    let dir = TempDir::new()?;
    let out = dir.path().join("b.json");
    let started = Instant::now();
    let output = bench(&["--out", &out.to_string_lossy(), "--steps", "3"])?;
    eprintln!(
        "default dolls, 3 steps, dev profile: {:?}",
        started.elapsed()
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let bytes = std::fs::read(&out)?;
    assert!(!bytes.contains(&b'\r'), "LF only");
    let found = results::load(&String::from_utf8(bytes)?)?;
    assert_eq!(found.values.len(), 6);
    for name in ["step_time_median", "step_time_p99"] {
        let dolls: Vec<Option<f64>> = found
            .values
            .iter()
            .filter(|v| v.name == name)
            .map(
                |v| match v.conditions.as_ref().and_then(|c| c.get("dolls")) {
                    Some(ConditionValue::Number(count)) => Some(*count),
                    _ => None,
                },
            )
            .collect();
        assert_eq!(dolls, [Some(1.0), Some(9.0), Some(30.0)], "{name}");
    }
    for value in &found.values {
        assert!(value.value.is_finite() && value.value > 0.0, "{value:?}");
        let build = value.conditions.as_ref().and_then(|c| c.get("build"));
        assert!(
            matches!(build, Some(ConditionValue::Text(t)) if t == "debug" || t == "release"),
            "{build:?}"
        );
    }
    assert_eq!(
        found.physics,
        Physics::Rapier(motion_sim::settings::standard())
    );
    assert_eq!(found.seeds, vec![7]);
    assert_eq!(found.question, None);
    assert!(found.command.starts_with("motion bench"));
    Ok(())
}

#[test]
fn an_existing_file_is_refused_before_measuring() -> TestResult {
    let dir = TempDir::new()?;
    let out = dir.path().join("b.json");
    std::fs::write(&out, "keep me")?;
    let output = refused_bench(&[
        "--out",
        &out.to_string_lossy(),
        "--steps",
        ENDLESS,
        "--dolls",
        "1",
    ])?;
    assert_ne!(output.status.code(), Some(0));
    assert!(stderr(&output).contains("b.json"), "{}", stderr(&output));
    assert_eq!(std::fs::read(&out)?, b"keep me");
    Ok(())
}

#[test]
fn nonsense_is_refused_before_measuring() -> TestResult {
    let dir = TempDir::new()?;
    let out = dir.path().join("b.json");
    let out_arg = out.to_string_lossy().into_owned();
    let cases: [(&[&str], &str); 3] = [
        (
            &["--dolls", "0", "--steps", ENDLESS],
            "a number of dolls is 0",
        ),
        (&["--dolls", "1,1", "--steps", ENDLESS], "given twice"),
        (&["--steps", "0"], "0 steps to time"),
    ];
    for (extra, reason) in cases {
        let mut args = vec!["--out", out_arg.as_str()];
        args.extend_from_slice(extra);
        let output = refused_bench(&args)?;
        assert_eq!(
            output.status.code(),
            Some(1),
            "{extra:?}: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains(reason),
            "{extra:?}: {}",
            stderr(&output)
        );
        assert!(!out.exists(), "{extra:?}");
    }
    Ok(())
}

#[test]
fn a_missing_folder_of_the_file_is_an_error_before_measuring() -> TestResult {
    let dir = TempDir::new()?;
    let out = dir.path().join("no-such-folder").join("b.json");
    let output = refused_bench(&["--out", &out.to_string_lossy(), "--steps", ENDLESS])?;
    assert_ne!(output.status.code(), Some(0));
    assert!(
        stderr(&output).contains("no-such-folder"),
        "{}",
        stderr(&output)
    );
    Ok(())
}

#[test]
fn outside_a_checkout_there_is_an_error() -> TestResult {
    let dir = TempDir::new()?;
    let bodies = dir.path().join("bodies");
    std::fs::create_dir(&bodies)?;
    std::fs::copy(
        repo_root().join("bodies/human.body.ron"),
        bodies.join("human.body.ron"),
    )?;
    let out = dir.path().join("b.json");
    // The ceiling is the parent of the temporary folder, so a repository above it is not found.
    let ceiling = dir.path().parent().unwrap_or(dir.path());
    let args = ["--out", &out.to_string_lossy(), "--steps", "3"];
    let output = command(dir.path(), ceiling, &args).output()?;
    assert_ne!(output.status.code(), Some(0));
    let message = stderr(&output);
    assert!(message.contains("not a git repository"), "{message}");
    assert!(!message.contains("panicked"), "{message}");
    assert!(!out.exists());
    Ok(())
}

#[test]
fn the_internal_pgs_iterations_are_written_to_the_file() -> TestResult {
    let dir = TempDir::new()?;
    let out = dir.path().join("b.json");
    let output = bench(&[
        "--out",
        &out.to_string_lossy(),
        "--steps",
        "3",
        "--dolls",
        "1",
        "--internal-pgs-iterations",
        "4",
    ])?;
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let found = results::load(&std::fs::read_to_string(&out)?)?;
    let mut expected = motion_sim::settings::standard();
    expected.internal_pgs_iterations = 4;
    assert_eq!(found.physics, Physics::Rapier(expected));
    Ok(())
}

#[test]
fn zero_internal_pgs_iterations_are_a_usage_error() -> TestResult {
    let dir = TempDir::new()?;
    let out = dir.path().join("b.json");
    let output = refused_bench(&[
        "--out",
        &out.to_string_lossy(),
        "--steps",
        ENDLESS,
        "--internal-pgs-iterations",
        "0",
    ])?;
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(!out.exists());
    Ok(())
}
