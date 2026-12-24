//! The `data-licences` check on real git repositories, through the library and the binary.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use xtask::checks::data_licences;
use xtask::verdict::Verdict;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// `abc`, the content the tests write.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

const HEADER: &str =
    "| File | Source | URL | Licence | Fetched | SHA-256 |\n|---|---|---|---|---|---|\n";

fn git(dir: &Path, args: &[&str]) -> TestResult {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("git {args:?}: {}", String::from_utf8_lossy(&output.stderr)).into())
    }
}

/// A git repository with the ignore rules of this one, so `data/` is ignored.
fn repo() -> TestResult<tempfile::TempDir> {
    let dir = tempfile::tempdir()?;
    git(dir.path(), &["init", "--quiet"])?;
    fs::write(
        dir.path().join(".gitignore"),
        "/data/*\n!/data/LICENSES.md\n",
    )?;
    Ok(dir)
}

fn write(root: &Path, path: &str, content: &str) -> TestResult {
    let full = root.join(path);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(full, content)?;
    Ok(())
}

fn entry(file: &str, hash: &str) -> String {
    format!("| {file} | s | https://x | CC0 | 2026-01-01 | {hash} |\n")
}

fn licences(root: &Path, rows: &[String]) -> TestResult {
    write(
        root,
        "data/LICENSES.md",
        &format!("# L\n\n{HEADER}{}", rows.concat()),
    )
}

/// The files the findings name.
fn files(verdict: &Verdict) -> Vec<&str> {
    verdict
        .findings
        .iter()
        .map(|finding| finding.file.as_deref().unwrap_or("-"))
        .collect()
}

// AC: MP-00.9
#[test]
fn data_is_ignored_by_git_but_the_licence_table_is_not() -> TestResult {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask has no parent folder")?;
    let check = |path: &str| -> TestResult<Option<i32>> {
        let status = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["check-ignore", "--quiet", path])
            .status()?;
        Ok(status.code())
    };
    assert_eq!(check("data/x.bvh")?, Some(0), "data/x.bvh is not ignored");
    assert_eq!(
        check("data/a/b.bvh")?,
        Some(0),
        "data/a/b.bvh is not ignored"
    );
    assert_eq!(check("data/LICENSES.md")?, Some(1), "the table is ignored");
    Ok(())
}

// AC: MP-00.9
#[test]
fn a_clean_repository_with_a_listed_file_passes() -> TestResult {
    let dir = repo()?;
    write(dir.path(), "data/a/b.bvh", "abc")?;
    licences(dir.path(), &[entry("a/b.bvh", ABC)])?;
    git(dir.path(), &["add", "-A"])?;
    let verdict = data_licences::run(dir.path())?;
    assert!(verdict.passed(), "{:?}", verdict.findings);
    Ok(())
}

// AC: MP-00.9
#[test]
fn a_tracked_file_in_data_fails() -> TestResult {
    let dir = repo()?;
    write(dir.path(), "data/walk.bvh", "abc")?;
    licences(dir.path(), &[entry("walk.bvh", ABC)])?;
    git(
        dir.path(),
        &["add", "-f", "data/walk.bvh", "data/LICENSES.md"],
    )?;
    let verdict = data_licences::run(dir.path())?;
    assert_eq!(files(&verdict), ["data/walk.bvh"]);
    Ok(())
}

// AC: MP-00.9
#[test]
fn a_tracked_motion_file_fails_outside_fixtures_only() -> TestResult {
    let dir = repo()?;
    licences(dir.path(), &[])?;
    write(dir.path(), "clips/a.FBX", "x")?;
    write(dir.path(), "crates/a/tests/fixtures/a.bvh", "x")?;
    git(dir.path(), &["add", "-A"])?;
    let verdict = data_licences::run(dir.path())?;
    assert_eq!(files(&verdict), ["clips/a.FBX"]);
    Ok(())
}

// AC: MP-00.9
#[test]
fn an_untracked_file_without_an_entry_fails_at_any_depth() -> TestResult {
    let dir = repo()?;
    licences(dir.path(), &[])?;
    write(dir.path(), "data/top.bin", "abc")?;
    write(dir.path(), "data/a/b/deep.bin", "abc")?;
    write(dir.path(), "data/.DS_Store", "abc")?;
    let verdict = data_licences::run(dir.path())?;
    assert_eq!(
        files(&verdict),
        ["data/.DS_Store", "data/a/b/deep.bin", "data/top.bin"]
    );
    Ok(())
}

// AC: MP-00.9
#[test]
fn a_changed_byte_fails() -> TestResult {
    let dir = repo()?;
    write(dir.path(), "data/a.bvh", "abd")?;
    licences(dir.path(), &[entry("a.bvh", ABC)])?;
    let verdict = data_licences::run(dir.path())?;
    assert_eq!(files(&verdict), ["data/a.bvh"]);
    Ok(())
}

// AC: MP-00.9
#[test]
fn an_entry_without_a_file_passes_with_a_note() -> TestResult {
    let dir = repo()?;
    licences(dir.path(), &[entry("gone.bvh", ABC)])?;
    let verdict = data_licences::run(dir.path())?;
    assert!(verdict.passed(), "{:?}", verdict.findings);
    assert_eq!(verdict.notes.len(), 1);
    Ok(())
}

// AC: MP-00.9
#[test]
fn a_missing_licence_table_fails_also_without_a_data_folder() -> TestResult {
    let dir = repo()?;
    let verdict = data_licences::run(dir.path())?;
    assert_eq!(files(&verdict), ["data/LICENSES.md"]);
    Ok(())
}

// AC: MP-00.9
#[test]
fn names_with_spaces_bars_and_umlauts_match_the_table() -> TestResult {
    let dir = repo()?;
    let mut rows = vec![entry("a b.bvh", ABC), entry("`lauf_\u{fc}.bvh`", ABC)];
    let mut names = vec!["a b.bvh", "lauf_\u{fc}.bvh"];
    // Windows does not allow `|` in a file name.
    if !cfg!(windows) {
        names.push("a|b.bvh");
        rows.push(entry("a\\|b.bvh", &ABC.to_ascii_uppercase()));
    }
    for name in names {
        write(dir.path(), &format!("data/{name}"), "abc")?;
    }
    licences(dir.path(), &rows)?;
    let verdict = data_licences::run(dir.path())?;
    assert!(verdict.passed(), "{:?}", verdict.findings);
    Ok(())
}

// AC: MP-00.9
#[test]
fn a_directory_that_is_not_a_work_tree_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    let error = data_licences::run(dir.path()).err().ok_or("no error")?;
    assert!(error.to_string().contains("git"), "{error}");
    Ok(())
}

fn binary(root: &Path) -> TestResult<Output> {
    let root = root.to_str().ok_or("temporary path is not UTF-8")?;
    Ok(Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["--root", root, "data-licences"])
        .env_remove("GITHUB_ACTIONS")
        .env_remove("GITHUB_EVENT_NAME")
        .env_remove("GITHUB_EVENT_PATH")
        .output()?)
}

// AC: MP-00.9
#[test]
fn the_command_exits_1_for_an_unlisted_file_and_0_otherwise() -> TestResult {
    let dir = repo()?;
    licences(dir.path(), &[])?;
    assert_eq!(binary(dir.path())?.status.code(), Some(0));
    write(dir.path(), "data/new.bin", "abc")?;
    let output = binary(dir.path())?;
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("data/new.bin"), "{stdout}");
    Ok(())
}

// AC: MP-00.9
#[test]
fn the_command_exits_2_outside_a_work_tree() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert_eq!(binary(dir.path())?.status.code(), Some(2));
    Ok(())
}
