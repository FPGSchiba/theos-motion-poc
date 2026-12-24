//! A pull request that conflicts with `main`: which files the watch names, and when.

use super::*;
use crate::git::fetch_limit::{SHORT, add_silent_origin};

// AC: MP-00.8
#[test]
fn a_conflict_prints_the_files_once() -> TestResult {
    let github = FakeGitHub::new().with_polls(vec![
        conflicting(),
        conflicting(),
        ended(PrLifecycle::Closed),
    ]);
    let got = run_with(github, conflicts(&["a.rs", "docs/status.md"]))?;
    assert_eq!(got.conflict_calls, 1);
    assert_eq!(
        got.lines[0],
        "pr #7 · CONFLICT with main in a.rs, docs/status.md · git merge origin/main, resolve, push"
    );
    assert_eq!(got.lines.len(), 2);
    Ok(())
}

fn conflicting_on(head: &str) -> Poll {
    Poll::Ok(
        pr(
            PrLifecycle::Open,
            Mergeable::Conflicting,
            MergeState::Dirty,
            head,
            &[],
        ),
        pending2(),
    )
}

// AC: MP-00.8
#[test]
fn a_new_head_that_still_conflicts_prints_its_files_again() -> TestResult {
    let github = FakeGitHub::new().with_polls(vec![
        conflicting_on("a"),
        conflicting_on("b"),
        ended(PrLifecycle::Closed),
    ]);
    let got = run_with(github, conflicts(&["a.rs"]))?;
    assert_eq!(got.conflict_calls, 2);
    let with_files: Vec<&String> = got.lines.iter().filter(|l| l.contains("in a.rs")).collect();
    assert_eq!(with_files.len(), 2, "{:?}", got.lines);
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_git_failure_names_the_step_and_status_only() -> TestResult {
    let github = FakeGitHub::new().with_polls(vec![conflicting(), ended(PrLifecycle::Closed)]);
    let mut finder = conflicts(&[]);
    finder.fail = true;
    let got = run_with(github, finder)?;
    assert_eq!(got.lines.len(), 2, "{:?}", got.lines);
    assert!(
        got.lines[0].contains("(files not available: git fetch failed, status 128)"),
        "{:?}",
        got.lines
    );
    assert!(got.lines.iter().all(|l| !l.contains("secret")));
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_fetch_that_hangs_does_not_hide_the_conflict() -> TestResult {
    let dir = init_repo()?;
    commit(dir.path(), "chore: initial")?;
    add_silent_origin(dir.path())?;
    let mut finder = GitConflicts {
        git: Git::new(dir.path()).with_fetch_limit(SHORT),
    };
    let github = FakeGitHub::new().with_polls(vec![conflicting(), ended(PrLifecycle::Closed)]);
    let options = Options {
        pr: 7,
        interval: POLL,
    };
    let mut out = Vec::new();
    watch(
        &github,
        &mut finder,
        &mut CountingSleeper(Vec::new()),
        &options,
        &BTreeSet::new(),
        &mut out,
    )?;
    let text = String::from_utf8(out)?;
    let line =
        "pr #7 · CONFLICT with main in (files not available: git fetch failed, no status) · ";
    assert!(text.starts_with(line), "{text}");
    Ok(())
}
