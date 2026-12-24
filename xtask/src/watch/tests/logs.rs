//! The logs of failed jobs: read once per job, read again after an error.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use super::*;

/// An output that the test can read while the watch still runs.
#[derive(Clone, Default)]
struct SharedOut(Rc<RefCell<Vec<u8>>>);

impl SharedOut {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.borrow()).into_owned()
    }
}

impl Write for SharedOut {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Keeps what was printed at the start of every sleep.
struct PrintedAtSleep {
    out: SharedOut,
    seen: Vec<(Duration, String)>,
}

impl Sleeper for PrintedAtSleep {
    fn sleep(&mut self, duration: Duration) {
        self.seen.push((duration, self.out.text()));
    }
}

fn one_failure(failing: &CheckState) -> Vec<Poll> {
    vec![
        Poll::Ok(open(MergeState::Blocked, "a"), vec![failing.clone()]),
        ended(PrLifecycle::Merged),
    ]
}

// AC: MP-00.8
#[test]
fn a_log_that_github_has_not_stored_yet_is_asked_for_again() -> TestResult {
    let failing = check("ci", "test", Bucket::Fail);
    let github = FakeGitHub::new()
        .with_polls(one_failure(&failing))
        .with_failed_log(&failing.link, Err(gh_error()))
        .with_failed_log(&failing.link, Err(gh_error()))
        .with_failed_log(&failing.link, Ok("##[error]boom".to_string()));
    let got = run_with(github, conflicts(&[]))?;
    assert_eq!(got.log_waits, 2);
    assert_eq!(got.lines[1], "    ##[error]boom", "{:?}", got.lines);
    assert_eq!(got.lines.len(), 3, "{:?}", got.lines);
    Ok(())
}

// AC: MP-00.8
#[test]
fn the_fail_line_is_printed_before_the_wait_for_the_log() -> TestResult {
    let failing = check("ci", "test", Bucket::Fail);
    let github = FakeGitHub::new()
        .with_polls(one_failure(&failing))
        .with_failed_log(&failing.link, Err(gh_error()))
        .with_failed_log(&failing.link, Ok("##[error]boom".to_string()));
    let mut out = SharedOut::default();
    let mut sleeper = PrintedAtSleep {
        out: out.clone(),
        seen: Vec::new(),
    };
    let options = Options {
        pr: 7,
        interval: POLL,
    };
    watch(
        &github,
        &mut conflicts(&[]),
        &mut sleeper,
        &options,
        &BTreeSet::new(),
        &mut out,
    )?;
    let (duration, printed) = &sleeper.seen[0];
    assert_eq!(*duration, LOG_RETRY_WAIT);
    assert!(printed.starts_with("pr #7 · FAIL ci / test"), "{printed:?}");
    assert_eq!(printed.lines().count(), 1, "{printed:?}");
    Ok(())
}

// AC: MP-00.8
#[test]
fn the_waits_for_the_logs_of_one_poll_have_one_limit() -> TestResult {
    let failing = vec![
        check("ci", "gate", Bucket::Fail),
        check("ci", "python", Bucket::Fail),
    ];
    let got = run(vec![
        Poll::Ok(open(MergeState::Blocked, "a"), failing),
        ended(PrLifecycle::Merged),
    ])?;
    assert_eq!(got.log_waits, LOG_RETRIES as usize);
    let unavailable = got
        .lines
        .iter()
        .filter(|line| line.starts_with("    (log not available: "));
    assert_eq!(unavailable.count(), 2, "{:?}", got.lines);
    assert!(LOG_RETRY_WAIT * LOG_RETRIES <= Duration::from_secs(60));
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_log_that_failed_to_read_is_read_again_later() -> TestResult {
    let failing = check("ci", "test", Bucket::Fail);
    let link = failing.link.clone();
    let blocked = |checks| Poll::Ok(open(MergeState::Blocked, "a"), checks);
    let mut github = FakeGitHub::new().with_polls(vec![
        blocked(vec![failing.clone()]),
        Poll::Ok(open(MergeState::Blocked, "b"), vec![failing.clone()]),
        ended(PrLifecycle::Merged),
    ]);
    // The first poll uses up its first try and every retry.
    for _ in 0..=LOG_RETRIES {
        github = github.with_failed_log(&link, Err(gh_error()));
    }
    let github = github.with_failed_log(&link, Ok("##[error]boom".to_string()));
    let got = run_with(github, conflicts(&[]))?;
    assert!(
        got.lines.iter().any(|l| l == "    ##[error]boom"),
        "{:?}",
        got.lines
    );
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_failed_job_log_is_read_once_per_job() -> TestResult {
    let failing = check("ci", "test", Bucket::Fail);
    let link = failing.link.clone();
    let poll = || Poll::Ok(open(MergeState::Blocked, "a"), vec![failing.clone()]);
    let github = FakeGitHub::new()
        .with_polls(vec![poll(), poll(), poll(), ended(PrLifecycle::Merged)])
        .with_failed_log(
            &link,
            Ok("##[error]Process completed with exit code 1.".to_string()),
        );
    let got = run_with(github, conflicts(&[]))?;
    let reads = got
        .github
        .calls()
        .into_iter()
        .filter(|c| matches!(c, Call::FailedLog(_)))
        .count();
    assert_eq!(reads, 1);
    assert_eq!(got.lines.len(), 3, "{:?}", got.lines);
    assert_eq!(
        got.lines[1],
        "    ##[error]Process completed with exit code 1."
    );
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_log_that_cannot_be_read_says_so() -> TestResult {
    let github = FakeGitHub::new().with_polls(vec![
        Poll::Ok(
            open(MergeState::Blocked, "a"),
            vec![check("ci", "test", Bucket::Fail)],
        ),
        ended(PrLifecycle::Merged),
    ]);
    let got = run_with(github, conflicts(&[]))?;
    assert!(
        got.lines[1].starts_with("    (log not available: "),
        "{:?}",
        got.lines
    );
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_check_that_is_not_a_job_has_no_log_to_read() -> TestResult {
    let mut guard = check("", "GitGuardian Security Checks", Bucket::Fail);
    guard.link = "https://dashboard.gitguardian.com".to_string();
    let got = run(vec![
        Poll::Ok(open(MergeState::Blocked, "a"), vec![guard]),
        ended(PrLifecycle::Merged),
    ])?;
    assert_eq!(
        got.lines,
        [
            "pr #7 · FAIL GitGuardian Security Checks · https://dashboard.gitguardian.com · \
             fix, check locally, push",
            "pr #7 · MERGED · stop watching; clean up the worktree",
        ]
    );
    assert!(
        got.github
            .calls()
            .iter()
            .all(|c| !matches!(c, Call::FailedLog(_)))
    );
    Ok(())
}
