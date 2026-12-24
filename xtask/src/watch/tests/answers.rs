//! Built answers of `gh`, read, classified and rendered, for every state of the watch.

use std::path::Path;

use serde_json::json;

use super::*;
use crate::github::gh_cli::run_output_within;
use crate::github::gh_pr::{Reply, read_checks, read_pr_state};
use crate::github::settings::Desired;
use crate::process::testing;

/// The bucket that [`watched`] reads as: the check is not on the pull request.
const ABSENT: &str = "absent";

/// The state word and the lines of the watch for two polls in a row that got the same built
/// answers of `gh`: a pull request in `state` with `labels`, and the checks of this repository,
/// all passed but for those in `buckets`. The required checks are those of the ruleset.
fn watched(
    state: [&str; 3],
    labels: &[&str],
    buckets: &[(&str, &str)],
) -> TestResult<(&'static str, Vec<String>)> {
    let reply = |answer: serde_json::Value| Reply {
        code: Some(0),
        stdout: answer.to_string(),
        stderr: String::new(),
    };
    let [state, mergeable, merge_state] = state;
    let labels: Vec<_> = labels.iter().map(|name| json!({"name": name})).collect();
    let view = json!({
        "state": state,
        "mergeable": mergeable,
        "mergeStateStatus": merge_state,
        "headRefOid": "eeed382b49e58347c16506be6e6fee64a16af8a6",
        "labels": labels,
    });
    let checks: Vec<_> = [
        ("ci", "gate"),
        ("ci", "test"),
        ("ci", "python"),
        ("pr", "pr"),
        ("approval", "approval"),
        ("platforms", "windows"),
        ("platforms", "macos"),
    ]
    .iter()
    .map(|(workflow, name)| {
        let bucket = buckets.iter().find(|(check, _)| check == name);
        json!({
            "workflow": workflow,
            "name": name,
            "bucket": bucket.map_or("pass", |(_, bucket)| bucket),
            "link": "https://github.com/o/r/actions/runs/1/job/2",
        })
    })
    .filter(|check| check["bucket"] != ABSENT)
    .collect();
    let snapshot = Snapshot {
        pr: read_pr_state(&reply(view), 7)?,
        checks: read_checks(&reply(json!(checks)), 7)?,
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask has no parent folder")?;
    let required = Desired::load(root)?.required_contexts()?;
    let state = classify(&snapshot, Some(&snapshot), &required);
    let word = state.kind.word();
    let texts = render(7, &events::Event::State(state))
        .into_iter()
        .filter_map(|line| match line {
            lines::Line::Text(text) => Some(text),
            lines::Line::Digest(_) => None,
        })
        .collect();
    Ok((word, texts))
}

// AC: MP-00.8
#[test]
fn an_answer_of_gh_for_every_state() -> TestResult {
    let blocked = ["OPEN", "MERGEABLE", "BLOCKED"];
    let unstable = ["OPEN", "MERGEABLE", "UNSTABLE"];
    let red_approval = &[("approval", "fail")][..];
    let mut seen = BTreeSet::new();
    for (expected, state, labels, buckets) in [
        ("MERGED", ["MERGED", "UNKNOWN", "UNKNOWN"], &[][..], &[][..]),
        ("CLOSED", ["CLOSED", "UNKNOWN", "UNKNOWN"], &[], &[]),
        ("CONFLICT", ["OPEN", "CONFLICTING", "DIRTY"], &[], &[]),
        ("FAIL", blocked, &[], &[("python", "fail")]),
        ("WAITING FOR JANN", blocked, &["needs-jann"], red_approval),
        // While `main` has no ruleset, no check is required and none blocks.
        ("WAITING FOR JANN", unstable, &["needs-jann"], red_approval),
        ("BEHIND", ["OPEN", "MERGEABLE", "BEHIND"], &[], &[]),
        ("PENDING", blocked, &[], &[("test", "pending")]),
        ("GREEN", ["OPEN", "MERGEABLE", "CLEAN"], &[], &[]),
    ] {
        let (word, lines) = watched(state, labels, buckets)?;
        assert_eq!(word, expected, "{state:?}");
        assert!(
            lines[0].starts_with(&format!("pr #7 · {expected}")),
            "{lines:?}"
        );
        seen.insert(word);
    }
    assert_eq!(seen, state::STATE_WORDS.into_iter().collect());
    Ok(())
}

// AC: MP-00.8
#[test]
fn neither_green_nor_waiting_while_a_required_check_is_absent() -> TestResult {
    let absent = ("python", ABSENT);
    let needs_jann = &["needs-jann"][..];
    let waiting = &[absent, ("approval", "fail")][..];
    for (state, labels, buckets) in [
        ("CLEAN", &[][..], &[absent][..]),
        ("BLOCKED", needs_jann, waiting),
        ("BEHIND", needs_jann, waiting),
        ("UNSTABLE", needs_jann, waiting),
    ] {
        let (_, lines) = watched(["OPEN", "MERGEABLE", state], labels, buckets)?;
        assert_eq!(
            lines,
            ["pr #7 · PENDING · 6/6 checks · not started: python"],
            "{state}"
        );
    }
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_failed_os_check_is_named_by_workflow_and_job() -> TestResult {
    // The OS checks are not required: GitHub calls the pull request unstable, not blocked.
    let state = ["OPEN", "MERGEABLE", "UNSTABLE"];
    let (word, lines) = watched(state, &[], &[("windows", "fail"), ("macos", "cancel")])?;
    assert_eq!(word, "FAIL");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("pr #7 · FAIL platforms / windows · "));
    assert!(lines[1].starts_with("pr #7 · FAIL platforms / macos · "));
    Ok(())
}

/// The error of a real child in the place of `gh` that hangs and is stopped.
fn hung() -> TestResult<Error> {
    let (program, args) = testing::child(testing::HANGS)?;
    let limit = Duration::from_millis(100);
    match run_output_within(program.as_os_str(), &args, "gh pr view 7", None, limit) {
        Err(error) => Ok(error),
        Ok(output) => Err(format!("the child ended: {output:?}").into()),
    }
}

// AC: MP-00.8
#[test]
fn a_poll_that_hangs_counts_as_a_failed_poll() -> TestResult {
    let mut polls = Vec::new();
    for _ in 0..ERRORS_BEFORE_REPORT {
        polls.push(Poll::Fail(hung()?));
    }
    polls.push(ended(PrLifecycle::Merged));
    let got = run(polls)?;
    assert_eq!(got.outcome, Outcome::Ended);
    assert_eq!(got.lines.len(), 2, "{:?}", got.lines);
    assert!(
        got.lines[0].starts_with("pr #7 · GITHUB ERROR · failed 5 times in a row: ")
            && got.lines[0].contains("`gh` gave no answer within"),
        "{:?}",
        got.lines
    );
    assert!(got.lines[1].contains("MERGED"), "{:?}", got.lines);
    Ok(())
}
