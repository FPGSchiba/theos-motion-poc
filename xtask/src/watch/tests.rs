//! Loop tests: a scripted GitHub, a sleeper that never waits and a conflict finder that counts.

use std::collections::BTreeSet;
use std::time::Duration;

use super::job_logs::{LOG_RETRIES, LOG_RETRY_WAIT};
use super::*;
use crate::Error;
use crate::git::testing::{TestResult, commit, git, init_repo};
use crate::github::fake::{Call, FakeGitHub, Poll};
use crate::github::{Bucket, CheckState, MergeState, Mergeable, PrLifecycle, PrState};

mod answers;
mod conflicts;
mod logs;
mod merged;

/// The time between two polls in these tests; every other sleep is a wait for a log.
const POLL: Duration = Duration::from_secs(30);

struct CountingSleeper(Vec<Duration>);

impl CountingSleeper {
    /// How many sleeps were between two polls and how many were waits for a log.
    fn counts(&self) -> (usize, usize) {
        let polls = self.0.iter().filter(|d| **d == POLL).count();
        let log_waits = self.0.iter().filter(|d| **d == LOG_RETRY_WAIT).count();
        assert_eq!(polls + log_waits, self.0.len(), "{:?}", self.0);
        (polls, log_waits)
    }
}

impl Sleeper for CountingSleeper {
    fn sleep(&mut self, duration: Duration) {
        self.0.push(duration);
    }
}

struct FakeConflicts {
    files: Vec<String>,
    calls: usize,
    /// The heads asked for, in order.
    heads: Vec<String>,
    /// Fail like a git step with a multi-line stderr.
    fail: bool,
}

impl ConflictFinder for FakeConflicts {
    fn files(&mut self, _pr: u64, head: &str) -> Result<Vec<String>> {
        self.calls += 1;
        self.heads.push(head.to_owned());
        if self.fail {
            return Err(Error::Command {
                program: "git".to_owned(),
                args: vec!["fetch".to_owned(), "origin".to_owned()],
                status: Some(128),
                stderr: "fatal: secret line one\nfatal: secret line two".to_owned(),
            });
        }
        Ok(self.files.clone())
    }
}

fn conflicts(files: &[&str]) -> FakeConflicts {
    FakeConflicts {
        files: files.iter().map(|f| (*f).to_string()).collect(),
        calls: 0,
        heads: Vec::new(),
        fail: false,
    }
}

fn pr(
    lifecycle: PrLifecycle,
    mergeable: Mergeable,
    merge_state: MergeState,
    head: &str,
    labels: &[&str],
) -> PrState {
    PrState {
        state: lifecycle,
        mergeable,
        merge_state,
        head: head.to_string(),
        labels: labels.iter().map(|l| (*l).to_string()).collect(),
    }
}

fn open(merge_state: MergeState, head: &str) -> PrState {
    pr(
        PrLifecycle::Open,
        Mergeable::Mergeable,
        merge_state,
        head,
        &[],
    )
}

fn ended(lifecycle: PrLifecycle) -> Poll {
    Poll::Ok(
        pr(lifecycle, Mergeable::Unknown, MergeState::Unknown, "a", &[]),
        vec![],
    )
}

fn check(workflow: &str, name: &str, bucket: Bucket) -> CheckState {
    CheckState {
        name: name.to_string(),
        workflow: workflow.to_string(),
        bucket,
        link: format!("https://github.com/o/r/actions/runs/1/job/{}", name.len()),
    }
}

fn pending2() -> Vec<CheckState> {
    vec![
        check("ci", "a", Bucket::Pending),
        check("ci", "b", Bucket::Pending),
    ]
}

fn passed3() -> Vec<CheckState> {
    vec![
        check("ci", "a", Bucket::Pass),
        check("ci", "b", Bucket::Pass),
        check("ci", "c", Bucket::Pass),
    ]
}

struct Run {
    outcome: Outcome,
    lines: Vec<String>,
    /// The sleeps between two polls.
    sleeps: usize,
    /// The waits for the log of a failed job.
    log_waits: usize,
    conflict_calls: usize,
    github: FakeGitHub,
}

fn run_with(github: FakeGitHub, mut finder: FakeConflicts) -> TestResult<Run> {
    let mut sleeper = CountingSleeper(Vec::new());
    let mut out = Vec::new();
    let options = Options {
        pr: 7,
        interval: POLL,
    };
    let outcome = watch(
        &github,
        &mut finder,
        &mut sleeper,
        &options,
        &BTreeSet::new(),
        &mut out,
    )?;
    let (sleeps, log_waits) = sleeper.counts();
    Ok(Run {
        outcome,
        lines: String::from_utf8(out)?.lines().map(str::to_owned).collect(),
        sleeps,
        log_waits,
        conflict_calls: finder.calls,
        github,
    })
}

fn run(polls: Vec<Poll>) -> TestResult<Run> {
    run_with(FakeGitHub::new().with_polls(polls), conflicts(&[]))
}

fn gh_error() -> Error {
    Error::GitHub {
        message: "gh pr view failed: status 502".to_string(),
    }
}

// AC: MP-00.8
#[test]
fn prints_the_state_first_then_one_line_per_change() -> TestResult {
    let got = run(vec![
        Poll::Ok(open(MergeState::Blocked, "a"), pending2()),
        Poll::Ok(open(MergeState::Blocked, "a"), pending2()),
        Poll::Ok(open(MergeState::Clean, "a"), passed3()),
        Poll::Ok(open(MergeState::Clean, "a"), passed3()),
        ended(PrLifecycle::Merged),
    ])?;
    assert_eq!(
        got.lines,
        [
            "pr #7 · PENDING · 0/2 checks",
            "pr #7 · PENDING · 3/3 checks",
            "pr #7 · GREEN · all 3 checks passed · waiting for merge",
            "pr #7 · MERGED · stop watching; clean up the worktree",
        ]
    );
    Ok(())
}

// AC: MP-00.8
#[test]
fn ends_on_merged() -> TestResult {
    let got = run(vec![
        Poll::Ok(open(MergeState::Blocked, "a"), pending2()),
        ended(PrLifecycle::Merged),
    ])?;
    assert_eq!(got.outcome, Outcome::Ended);
    assert_eq!(got.sleeps, 1);
    Ok(())
}

// AC: MP-00.8
#[test]
fn ends_on_closed() -> TestResult {
    let got = run(vec![
        Poll::Ok(open(MergeState::Blocked, "a"), pending2()),
        Poll::Ok(open(MergeState::Blocked, "a"), pending2()),
        ended(PrLifecycle::Closed),
    ])?;
    assert_eq!(got.outcome, Outcome::Ended);
    assert_eq!(got.sleeps, 2);
    assert_eq!(
        got.lines.last().map(String::as_str),
        Some("pr #7 · CLOSED · stop watching")
    );
    Ok(())
}

// AC: MP-00.8
#[test]
fn late_checks_delay_green() -> TestResult {
    let all = |bucket| {
        vec![
            check("pr", "title", Bucket::Pass),
            check("approval", "approval", Bucket::Pass),
            check("ci", "test", bucket),
        ]
    };
    let got = run(vec![
        Poll::Ok(
            open(MergeState::Clean, "a"),
            vec![
                check("pr", "title", Bucket::Pass),
                check("approval", "approval", Bucket::Pass),
            ],
        ),
        Poll::Ok(open(MergeState::Blocked, "a"), all(Bucket::Pending)),
        Poll::Ok(open(MergeState::Clean, "a"), all(Bucket::Pass)),
        Poll::Ok(open(MergeState::Clean, "a"), all(Bucket::Pass)),
        ended(PrLifecycle::Merged),
    ])?;
    assert_eq!(
        got.lines[..3],
        [
            "pr #7 · PENDING · 2/2 checks",
            "pr #7 · PENDING · 2/3 checks",
            "pr #7 · GREEN · all 3 checks passed · waiting for merge",
        ]
    );
    Ok(())
}

// AC: MP-00.8
#[test]
fn pr_watch_without_a_number_uses_the_branch() -> TestResult {
    let dir = init_repo()?;
    let first = commit(dir.path(), "feat: first")?;
    git(dir.path(), &["switch", "-q", "-c", "phase/x"])?;
    let repo = Git::new(dir.path());
    let github = FakeGitHub::new().with_branch_pr("phase/x", Some(7));
    assert_eq!(resolve_pr(&github, &repo, None)?, Ok(7));
    assert_eq!(resolve_pr(&github, &repo, Some(9))?, Ok(9));
    let none = FakeGitHub::new().with_branch_pr("phase/x", None);
    assert_eq!(
        resolve_pr(&none, &repo, None)?,
        Err("no pull request for branch phase/x".to_string())
    );
    git(dir.path(), &["switch", "-q", "--detach", &first])?;
    assert_eq!(
        resolve_pr(&none, &repo, None)?,
        Err("no pull request: HEAD is not on a branch".to_string())
    );
    Ok(())
}

// AC: MP-00.8
#[test]
fn new_head_starts_afresh() -> TestResult {
    let failing = vec![check("ci", "test", Bucket::Fail)];
    let got = run(vec![
        Poll::Ok(open(MergeState::Blocked, "aaaaaaaaa"), failing.clone()),
        Poll::Ok(
            open(MergeState::Blocked, "bbbbbbbbb"),
            vec![check("ci", "test", Bucket::Pending)],
        ),
        Poll::Ok(open(MergeState::Blocked, "bbbbbbbbb"), failing),
        ended(PrLifecycle::Merged),
    ])?;
    let fail = "pr #7 · FAIL ci / test";
    assert!(got.lines[0].starts_with(fail), "{:?}", got.lines);
    assert_eq!(
        got.lines[2],
        "pr #7 · PENDING · new head bbbbbbb · 0/1 checks"
    );
    assert!(got.lines[3].starts_with(fail), "{:?}", got.lines);
    Ok(())
}

// AC: MP-00.8
#[test]
fn four_errors_print_nothing_five_print_one_then_the_state() -> TestResult {
    let four = run(vec![
        Poll::Fail(gh_error()),
        Poll::Fail(gh_error()),
        Poll::Fail(gh_error()),
        Poll::Fail(gh_error()),
        ended(PrLifecycle::Merged),
    ])?;
    assert_eq!(
        four.lines,
        ["pr #7 · MERGED · stop watching; clean up the worktree"]
    );

    let mut polls: Vec<Poll> = (0..6).map(|_| Poll::Fail(gh_error())).collect();
    polls.push(Poll::Ok(open(MergeState::Blocked, "a"), pending2()));
    polls.push(ended(PrLifecycle::Merged));
    let got = run(polls)?;
    assert_eq!(got.lines.len(), 3, "{:?}", got.lines);
    assert_eq!(
        got.lines[0],
        "pr #7 · GITHUB ERROR · failed 5 times in a row: GitHub: gh pr view failed: status 502 · retrying"
    );
    assert_eq!(got.lines[1], "pr #7 · PENDING · 0/2 checks");
    assert!(got.lines[2].contains("MERGED"));
    assert_eq!(got.outcome, Outcome::Ended);
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_state_seen_before_an_error_is_printed_again_after_it() -> TestResult {
    let mut polls = vec![Poll::Ok(open(MergeState::Blocked, "a"), pending2())];
    polls.extend((0..5).map(|_| Poll::Fail(gh_error())));
    polls.push(Poll::Ok(open(MergeState::Blocked, "a"), pending2()));
    polls.push(ended(PrLifecycle::Merged));
    let got = run(polls)?;
    assert_eq!(got.lines.len(), 4, "{:?}", got.lines);
    assert_eq!(got.lines[0], got.lines[2]);
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_missing_pull_request_ends_with_not_found() -> TestResult {
    let got = run(vec![Poll::Fail(Error::Missing {
        what: "pull request #7".to_string(),
    })])?;
    assert_eq!(
        got.outcome,
        Outcome::NotFound("pr #7 · cannot watch: missing pull request #7".to_string())
    );
    assert_eq!(got.lines, Vec::<String>::new());
    assert_eq!(got.sleeps, 0);
    Ok(())
}

fn conflicting() -> Poll {
    Poll::Ok(
        pr(
            PrLifecycle::Open,
            Mergeable::Conflicting,
            MergeState::Dirty,
            "a",
            &[],
        ),
        pending2(),
    )
}

// AC: MP-00.8
#[test]
fn waiting_for_jann_keeps_watching_and_reports_a_later_conflict() -> TestResult {
    let waiting = |mergeable, merge_state| {
        Poll::Ok(
            pr(
                PrLifecycle::Open,
                mergeable,
                merge_state,
                "a",
                &["needs-jann"],
            ),
            vec![
                check("ci", "test", Bucket::Pass),
                check("approval", "approval", Bucket::Fail),
            ],
        )
    };
    let got = run(vec![
        waiting(Mergeable::Mergeable, MergeState::Blocked),
        waiting(Mergeable::Mergeable, MergeState::Blocked),
        waiting(Mergeable::Conflicting, MergeState::Dirty),
        ended(PrLifecycle::Merged),
    ])?;
    assert_eq!(got.lines[0], "pr #7 · PENDING · 2/2 checks");
    assert_eq!(
        got.lines[1],
        "pr #7 · WAITING FOR JANN · nothing to do until he approves"
    );
    assert!(
        got.lines[2].contains("CONFLICT with main"),
        "{:?}",
        got.lines
    );
    assert!(got.lines[3].contains("MERGED"));
    assert_eq!(got.outcome, Outcome::Ended);
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_blip_of_up_to_four_errors_prints_nothing_new() -> TestResult {
    for blips in 1..ERRORS_BEFORE_REPORT {
        let mut polls = vec![Poll::Ok(open(MergeState::Blocked, "a"), pending2())];
        polls.extend((0..blips).map(|_| Poll::Fail(gh_error())));
        polls.push(Poll::Ok(open(MergeState::Blocked, "a"), pending2()));
        polls.push(ended(PrLifecycle::Merged));
        let got = run(polls)?;
        assert_eq!(got.lines.len(), 2, "{blips}: {:?}", got.lines);
    }
    Ok(())
}

// AC: MP-00.8
#[test]
fn every_written_line_is_one_clean_line() -> TestResult {
    let mut bad = check("work\nflow\u{1b}[31m", "na\nme\u{1b}[1m", Bucket::Fail);
    bad.link = "https://x.test/a\nb\u{1b}[0m".to_string();
    let polls = vec![
        Poll::Ok(open(MergeState::Blocked, "a"), vec![bad]),
        conflicting(),
        ended(PrLifecycle::Merged),
    ];
    let got = run_with(
        FakeGitHub::new().with_polls(polls),
        conflicts(&["we\nird\u{1b}[1m.rs"]),
    )?;
    assert!(got.lines.len() >= 3, "{:?}", got.lines);
    for line in &got.lines {
        assert!(!line.contains('\u{1b}') && !line.contains('\r'), "{line:?}");
        assert!(
            line.starts_with("pr #7 · ") || line.starts_with("    "),
            "{line:?}"
        );
    }
    assert!(
        got.lines[0].starts_with("pr #7 · FAIL work flow / na me · https://x.test/a b"),
        "{:?}",
        got.lines
    );
    assert!(
        got.lines.iter().any(|l| l.contains("in we ird.rs")),
        "{:?}",
        got.lines
    );
    Ok(())
}

// AC: MP-00.8
#[test]
fn cannot_watch_names_our_own_error() {
    let missing = Error::Missing {
        what: "the `gh` login".to_string(),
    };
    assert_eq!(
        cannot_watch(&missing),
        "cannot watch: missing the `gh` login"
    );
    assert_eq!(
        cannot_watch(&gh_error()),
        "cannot watch: GitHub: gh pr view failed: status 502"
    );
}

// AC: MP-00.8
#[test]
fn cannot_watch_keeps_git_stderr_off_the_line() {
    let git = Error::Command {
        program: "git".to_owned(),
        args: vec!["rev-parse".to_owned(), "--abbrev-ref".to_owned()],
        status: Some(128),
        stderr: "fatal: first line\nsecond line".to_owned(),
    };
    assert_eq!(
        cannot_watch(&git),
        "cannot watch: git rev-parse failed, status 128"
    );
}

// AC: MP-00.8
#[test]
fn a_draft_with_finished_checks_says_to_mark_it_ready() -> TestResult {
    let got = run(vec![
        Poll::Ok(open(MergeState::Draft, "a"), passed3()),
        ended(PrLifecycle::Closed),
    ])?;
    assert_eq!(
        got.lines[0],
        "pr #7 · PENDING · 3/3 checks · draft: mark it ready for review"
    );
    Ok(())
}
