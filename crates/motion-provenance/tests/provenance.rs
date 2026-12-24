//! Provenance: the command line, the commit of a repository, the machine, and a results file
//! built from them. Repositories are made in temporary folders with the `git` of the machine.

use std::error::Error;
use std::path::Path;
use std::process::Command;

use motion_formats::results;
use motion_provenance::{ProvenanceError, collect, command_line, commit, machine};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

/// Runs `git` in `dir` with an identity of its own and no signing.
fn git(dir: &Path, args: &[&str]) -> TestResult {
    let status = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()?;
    assert!(status.success(), "git {args:?} failed");
    Ok(())
}

/// A repository with one commit that tracks `tracked.txt`.
fn repository() -> Result<TempDir, Box<dyn Error>> {
    let dir = TempDir::new()?;
    git(dir.path(), &["init", "--quiet"])?;
    std::fs::write(dir.path().join("tracked.txt"), "one\n")?;
    git(dir.path(), &["add", "tracked.txt"])?;
    git(dir.path(), &["commit", "--quiet", "-m", "first"])?;
    Ok(dir)
}

#[test]
fn command_line_keeps_the_file_name_of_the_program_only() {
    assert_eq!(
        command_line(["/x/motion.exe", "bench", "a b"]),
        "motion bench \"a b\""
    );
    assert_eq!(command_line(["C:\\bin\\motion.exe", "x"]), "motion x");
}

#[test]
fn command_line_strips_exe_in_any_case_and_only_at_the_end() {
    assert_eq!(command_line(["C:\\MOTION.EXE", "x"]), "MOTION x");
    assert_eq!(command_line(["motion.Exe"]), "motion");
    assert_eq!(command_line(["motion.exe.bak"]), "motion.exe.bak");
    // A multi-byte character where the suffix would start must not panic.
    assert_eq!(command_line(["mötion"]), "mötion");
    assert_eq!(command_line(["ö.ex"]), "ö.ex");
}

#[test]
fn command_line_quotes_an_empty_argument_and_a_quote() {
    assert_eq!(command_line(["motion", ""]), "motion \"\"");
    assert_eq!(command_line(["motion", "a\"b"]), "motion \"a\\\"b\"");
}

#[test]
fn command_line_of_nothing_is_empty() {
    assert_eq!(command_line(Vec::<String>::new()), "");
}

#[test]
fn commit_is_a_full_hash_and_clean() -> TestResult {
    let repo = repository()?;
    let found = commit(repo.path())?;
    assert_eq!(found.hash.len(), 40);
    assert!(found.hash.chars().all(|c| c.is_ascii_hexdigit()));
    assert!(!found.dirty);
    Ok(())
}

#[test]
fn a_changed_tracked_file_makes_the_commit_dirty() -> TestResult {
    let repo = repository()?;
    std::fs::write(repo.path().join("tracked.txt"), "two\n")?;
    assert!(commit(repo.path())?.dirty);
    Ok(())
}

#[test]
fn an_untracked_file_does_not_make_the_commit_dirty() -> TestResult {
    let repo = repository()?;
    std::fs::write(repo.path().join("new.txt"), "x\n")?;
    assert!(!commit(repo.path())?.dirty);
    Ok(())
}

#[test]
fn a_folder_that_is_no_repository_is_named() -> TestResult {
    // A `.git` file that points nowhere stops git from looking in the folders above, so the test
    // also holds when the temporary folder lies inside a work tree.
    let dir = TempDir::new()?;
    std::fs::write(dir.path().join(".git"), "gitdir: ./no-such-folder\n")?;
    match commit(dir.path()) {
        Err(ProvenanceError::NotARepository { folder }) => assert_eq!(folder, dir.path()),
        other => return Err(format!("expected NotARepository, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn a_repository_without_a_commit_is_a_git_error() -> TestResult {
    let dir = TempDir::new()?;
    git(dir.path(), &["init", "--quiet"])?;
    assert!(matches!(
        commit(dir.path()),
        Err(ProvenanceError::Git { .. })
    ));
    Ok(())
}

#[test]
fn the_machine_is_described() -> TestResult {
    let machine = machine()?;
    assert_ne!(machine.os, "");
    assert_ne!(machine.arch, "");
    assert_ne!(machine.cpu.trim(), "");
    assert!(machine.cores >= 1);
    Ok(())
}

#[test]
fn collected_provenance_fits_a_results_file() -> TestResult {
    let repo = repository()?;
    let provenance = collect(["motion", "bench"], repo.path())?;
    assert_eq!(provenance.command, "motion bench");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/contracts/examples/sweep.results.json");
    let mut file = results::load(&std::fs::read_to_string(path)?)?;
    file.command = provenance.command;
    file.commit = provenance.commit;
    file.dirty = provenance.dirty;
    file.machine = provenance.machine;
    results::validate(&file)?;
    Ok(())
}
