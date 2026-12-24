//! `motion bench`: the results file, the refusals and the folders it runs in.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Instant;

use motion_formats::results::{self, Physics};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

/// The root of the repository, where the paths of the contracts start.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs `motion bench` in `dir`; git may not look for a repository above `ceiling`.
fn bench_in(dir: &Path, ceiling: &Path, args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_motion"))
        .arg("bench")
        .args(args)
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", ceiling)
        .output()
}

fn bench(args: &[&str]) -> std::io::Result<Output> {
    let root = repo_root();
    bench_in(&root, &root, args)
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
    let mut dolls: Vec<String> = found
        .values
        .iter()
        .filter_map(|v| v.conditions.as_ref())
        .map(|c| format!("{c:?}"))
        .collect();
    dolls.sort();
    dolls.dedup();
    assert_eq!(dolls.len(), 3, "one point per number of dolls: {dolls:?}");
    for count in ["1.0", "9.0", "30.0"] {
        assert!(
            dolls.iter().any(|d| d.contains(count)),
            "{count} in {dolls:?}"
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
fn an_existing_file_is_not_overwritten() -> TestResult {
    let dir = TempDir::new()?;
    let out = dir.path().join("b.json");
    std::fs::write(&out, "keep me")?;
    let output = bench(&[
        "--out",
        &out.to_string_lossy(),
        "--steps",
        "3",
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
    for extra in [["--dolls", "0"], ["--dolls", "1,1"], ["--steps", "0"]] {
        let started = Instant::now();
        let output = bench(&["--out", &out_arg, extra[0], extra[1]])?;
        assert_ne!(output.status.code(), Some(0), "{extra:?}");
        assert!(!stderr(&output).contains("panicked"), "{extra:?}");
        assert!(!out.exists(), "{extra:?}");
        assert!(started.elapsed().as_secs() < 5, "{extra:?} measured");
    }
    Ok(())
}

#[test]
fn a_missing_folder_of_the_file_is_an_error_before_measuring() -> TestResult {
    let dir = TempDir::new()?;
    let out = dir.path().join("no-such-folder").join("b.json");
    let started = Instant::now();
    let output = bench(&["--out", &out.to_string_lossy()])?;
    assert_ne!(output.status.code(), Some(0));
    assert!(
        stderr(&output).contains("no-such-folder"),
        "{}",
        stderr(&output)
    );
    assert!(started.elapsed().as_secs() < 5, "measured");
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
    let output = bench_in(
        dir.path(),
        ceiling,
        &["--out", &out.to_string_lossy(), "--steps", "3"],
    )?;
    assert_ne!(output.status.code(), Some(0));
    let message = stderr(&output);
    assert!(message.contains("not a git repository"), "{message}");
    assert!(!message.contains("panicked"), "{message}");
    assert!(!out.exists());
    Ok(())
}
