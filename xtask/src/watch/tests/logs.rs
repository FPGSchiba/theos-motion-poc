//! The logs of failed jobs: read once per job, read again after an error.

use super::*;

// AC: MP-00.8
#[test]
fn a_log_that_failed_to_read_is_read_again_later() -> TestResult {
    let failing = check("ci", "test", Bucket::Fail);
    let link = failing.link.clone();
    let blocked = |checks| Poll::Ok(open(MergeState::Blocked, "a"), checks);
    let github = FakeGitHub::new()
        .with_polls(vec![
            blocked(vec![failing.clone()]),
            Poll::Ok(open(MergeState::Blocked, "b"), vec![failing.clone()]),
            ended(PrLifecycle::Merged),
        ])
        .with_failed_log(&link, Err(gh_error()))
        .with_failed_log(&link, Ok("##[error]boom".to_string()));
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
            "pr #7 · FAIL GitGuardian Security Checks · https://dashboard.gitguardian.com · fix, check locally, push",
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
