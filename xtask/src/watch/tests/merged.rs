//! A merged pull request, and the watch of the checks that still run after the merge.

use super::*;

fn merged_with(checks: Vec<CheckState>) -> Poll {
    Poll::Ok(
        pr(
            PrLifecycle::Merged,
            Mergeable::Unknown,
            MergeState::Unknown,
            "a",
            &[],
        ),
        checks,
    )
}

fn run_after_merge(polls: Vec<Poll>) -> TestResult<Run> {
    let github = FakeGitHub::new().with_polls(polls);
    let mut sleeper = CountingSleeper(Vec::new());
    let mut out = Vec::new();
    let options = Options {
        pr: 7,
        interval: POLL,
    };
    let outcome = after_merge::watch(&github, &mut sleeper, &options, &mut out)?;
    let (sleeps, log_waits) = sleeper.counts();
    Ok(Run {
        outcome,
        lines: String::from_utf8(out)?.lines().map(str::to_owned).collect(),
        sleeps,
        log_waits,
        conflict_calls: 0,
        github,
    })
}

fn three(a: Bucket, b: Bucket, c: Bucket) -> Vec<CheckState> {
    vec![
        check("ci", "gate", a),
        check("platforms", "windows", b),
        check("platforms", "macos", c),
    ]
}

#[test]
fn a_merge_with_running_checks_names_them_and_the_follow_up() -> TestResult {
    let got = run(vec![merged_with(vec![
        check("platforms", "windows", Bucket::Pending),
        check("platforms", "macos", Bucket::Pending),
        check("ci", "gate", Bucket::Pass),
    ])])?;
    assert_eq!(got.outcome, Outcome::Ended);
    assert_eq!(
        got.lines,
        [
            "pr #7 · MERGED · still running: platforms / windows, platforms / macos · watch them: cargo xtask pr-watch 7 --after-merge"
        ]
    );
    Ok(())
}

#[test]
fn a_merge_without_running_checks_prints_the_line_of_today() -> TestResult {
    let got = run(vec![merged_with(passed3())])?;
    assert_eq!(
        got.lines,
        ["pr #7 · MERGED · stop watching; clean up the worktree"]
    );
    Ok(())
}

#[test]
fn after_merge_reports_progress_failures_and_the_end() -> TestResult {
    let got = run_after_merge(vec![
        merged_with(three(Bucket::Pass, Bucket::Pending, Bucket::Pending)),
        merged_with(three(Bucket::Pass, Bucket::Pending, Bucket::Pending)),
        merged_with(three(Bucket::Pass, Bucket::Fail, Bucket::Pending)),
        merged_with(three(Bucket::Pass, Bucket::Fail, Bucket::Pass)),
    ])?;
    assert_eq!(got.outcome, Outcome::Ended);
    assert_eq!(got.sleeps, 3);
    assert_eq!(got.log_waits, LOG_RETRIES as usize);
    assert_eq!(
        got.lines,
        [
            "pr #7 · PENDING · 1/3 checks",
            "pr #7 · PENDING · 2/3 checks",
            "pr #7 · FAIL platforms / windows · https://github.com/o/r/actions/runs/1/job/7 · \
             fix on a new branch from main",
            "    (log not available: GitHub: gh api <job logs>: no log scripted)",
            "pr #7 · AFTER MERGE · 1 failed",
        ]
    );
    Ok(())
}

#[test]
fn after_merge_with_nothing_running_ends_at_once() -> TestResult {
    let got = run_after_merge(vec![merged_with(passed3())])?;
    assert_eq!(got.outcome, Outcome::Ended);
    assert_eq!(got.sleeps, 0);
    assert_eq!(got.lines, ["pr #7 · AFTER MERGE · all 3 checks passed"]);
    Ok(())
}

#[test]
fn after_merge_on_an_open_pull_request_says_so() -> TestResult {
    let got = run_after_merge(vec![Poll::Ok(open(MergeState::Blocked, "a"), pending2())])?;
    let line = "pr #7 · not merged · use cargo xtask pr-watch 7".to_string();
    assert_eq!(got.outcome, Outcome::NotMerged(line.clone()));
    assert_eq!(got.lines, [line]);
    let got = run_after_merge(vec![ended(PrLifecycle::Closed)])?;
    assert_eq!(got.outcome, Outcome::Ended);
    assert_eq!(got.lines, ["pr #7 · CLOSED · stop watching"]);
    Ok(())
}

#[test]
fn after_merge_retries_github_errors() -> TestResult {
    let mut polls: Vec<Poll> = (0..5).map(|_| Poll::Fail(gh_error())).collect();
    polls.push(merged_with(passed3()));
    let got = run_after_merge(polls)?;
    assert_eq!(got.outcome, Outcome::Ended);
    assert_eq!(
        got.lines,
        [
            "pr #7 · GITHUB ERROR · failed 5 times in a row: GitHub: gh pr view failed: status 502 · retrying",
            "pr #7 · AFTER MERGE · all 3 checks passed",
        ]
    );
    Ok(())
}
