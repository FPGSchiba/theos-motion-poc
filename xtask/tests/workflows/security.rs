//! Rules that hold for every workflow: what a job may do, what it trusts and that it cannot pass
//! without its check.

use crate::support::{
    ACTIONS, APPROVAL, SETTINGS, TestResult, WORKFLOWS, all_jobs, entries, every_step, keys, parse,
    read, required_jobs,
};

/// The expression that is the workflow token.
const TOKEN: &str = "${{ github.token }}";

/// The longest a job may run, in minutes.
const LONGEST: i64 = 60;

// AC: MP-00.2
#[test]
fn every_job_has_a_timeout() -> TestResult {
    for job in all_jobs()? {
        let timeout = job.node["timeout-minutes"].as_i64();
        assert!(
            timeout.is_some_and(|minutes| (1..=LONGEST).contains(&minutes)),
            "{} / {}: {timeout:?}",
            job.file,
            job.id
        );
    }
    Ok(())
}

// AC: MP-00.2, MP-00.4
#[test]
fn only_approval_may_write() -> TestResult {
    for file in WORKFLOWS {
        assert_eq!(
            entries(&parse(file)?["permissions"])?,
            [("contents".to_owned(), "read".to_owned())],
            "{file}"
        );
    }
    for job in all_jobs()? {
        // The permissions of a job replace those of its workflow.
        let expected: &[(&str, &str)] = match job.file {
            APPROVAL => &[
                ("contents", "read"),
                ("pull-requests", "write"),
                ("issues", "write"),
            ],
            SETTINGS => &[("contents", "read"), ("issues", "read")],
            _ => &[],
        };
        let expected: Vec<(String, String)> = expected
            .iter()
            .map(|(scope, access)| ((*scope).to_owned(), (*access).to_owned()))
            .collect();
        assert_eq!(
            entries(&job.node["permissions"])?,
            expected,
            "{} / {}",
            job.file,
            job.id
        );
    }
    Ok(())
}

// AC: MP-00.4
#[test]
fn no_workflow_runs_with_the_rights_of_main_for_a_pull_request() -> TestResult {
    for file in WORKFLOWS {
        for event in keys(&parse(file)?["on"])? {
            assert!(
                !["pull_request_target", "workflow_run"].contains(&event.as_str()),
                "{file}: {event}"
            );
        }
    }
    Ok(())
}

// AC: MP-00.2
#[test]
fn a_required_job_always_runs_and_reports_the_result_of_its_check() -> TestResult {
    for job in required_jobs()? {
        // GitHub counts a skipped required job as passed.
        for key in ["if", "needs", "strategy"] {
            assert!(job.node[key].is_badvalue(), "{} has `{key}`", job.id);
        }
        let last = job.steps()?.last().ok_or("no steps")?;
        assert!(last["if"].is_badvalue(), "{}", job.id);
    }
    for file in WORKFLOWS.iter().chain(&ACTIONS) {
        assert!(!read(file)?.contains("continue-on-error"), "{file}");
    }
    Ok(())
}

// AC: MP-00.2
#[test]
fn actions_from_outside_are_pinned_by_commit() -> TestResult {
    let mut outside = 0;
    for file in WORKFLOWS.iter().chain(&ACTIONS) {
        for line in read(file)?.lines() {
            let line = line.trim_start().trim_start_matches("- ");
            let Some(uses) = line.strip_prefix("uses: ") else {
                continue;
            };
            if uses.starts_with("./") {
                continue;
            }
            outside += 1;
            let (pinned, version) = uses.split_once(" # ").ok_or("no version comment")?;
            let (_, commit) = pinned.split_once('@').ok_or("no commit")?;
            assert!(
                commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()),
                "{file}: {uses}"
            );
            assert!(
                version
                    .strip_prefix('v')
                    .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit())),
                "{file}: {uses}"
            );
        }
    }
    // The lines above are found by their text; the parsed files must have as many.
    let parsed = every_step()?
        .iter()
        .filter_map(|(_, step)| step["uses"].as_str())
        .filter(|uses| !uses.starts_with("./"))
        .count();
    assert_eq!(outside, parsed);
    assert!(outside > 0);
    Ok(())
}

// AC: MP-00.2
#[test]
fn no_command_contains_an_expression() -> TestResult {
    // The runner pastes the value of an expression into the script, so the title of a pull request
    // could be a command. A value reaches a script through `env`, or xtask reads the event.
    for (place, step) in every_step()? {
        for key in ["run", "shell"] {
            let text = step[key].as_str().unwrap_or_default();
            assert!(!text.contains("${{"), "{place}: {text}");
        }
    }
    Ok(())
}

// AC: MP-00.2
#[test]
fn no_text_of_a_pull_request_is_used() -> TestResult {
    for file in WORKFLOWS.iter().chain(&ACTIONS) {
        let text = read(file)?;
        for written_by_the_author in [
            "pull_request.title",
            "pull_request.body",
            "head.ref",
            "head_ref",
            "ref_name",
            "head_commit",
        ] {
            assert!(
                !text.contains(written_by_the_author),
                "{file}: {written_by_the_author}"
            );
        }
    }
    Ok(())
}

// AC: MP-00.4
#[test]
fn only_approval_keeps_the_git_credentials() -> TestResult {
    for job in all_jobs()? {
        let checkouts = job.steps_using("actions/checkout")?;
        assert!(!checkouts.is_empty(), "{}", job.id);
        for step in checkouts {
            let expected = job.file == APPROVAL;
            assert_eq!(
                step["with"]["persist-credentials"].as_bool(),
                Some(expected),
                "{} / {}",
                job.file,
                job.id
            );
        }
    }
    Ok(())
}

// AC: MP-00.4
#[test]
fn the_token_reaches_only_the_steps_that_call_github() -> TestResult {
    let mut with_token = Vec::new();
    for (place, step) in every_step()? {
        for (name, value) in entries(&step["env"])? {
            if value.contains("token") || value.contains("secrets") {
                assert_eq!((name.as_str(), value.as_str()), ("GH_TOKEN", TOKEN));
                with_token.push((place.clone(), step["run"].as_str().map(str::to_owned)));
            }
        }
        for (_, value) in entries(&step["with"])? {
            assert!(
                !value.contains("token") && !value.contains("secrets"),
                "{place}"
            );
        }
    }
    let run = |arguments: &str| Some(format!("{}{arguments}", crate::support::CACHED_XTASK));
    assert_eq!(
        with_token,
        [
            (format!("{APPROVAL} / approval"), run("approval")),
            (format!("{SETTINGS} / settings"), run("github check")),
        ]
    );
    // No workflow and no job hands it to every step.
    for file in WORKFLOWS {
        assert!(!format!("{:?}", parse(file)?["env"]).contains("token"));
    }
    for job in all_jobs()? {
        assert!(job.node["env"].is_badvalue(), "{} / {}", job.file, job.id);
    }
    Ok(())
}

// AC: MP-00.3, MP-00.4
#[test]
fn a_job_that_reads_history_fetches_it() -> TestResult {
    // These commands read the commits since the merge base with `main`. Without the history they
    // cannot tell what changed.
    let reads_history = [" gate ", " needs ", " approval"];
    let mut found = 0;
    for job in all_jobs()? {
        let commands = job.commands()?;
        if !commands
            .iter()
            .any(|command| reads_history.iter().any(|read| command.contains(read)))
        {
            continue;
        }
        found += 1;
        for step in job.steps_using("actions/checkout")? {
            assert_eq!(
                step["with"]["fetch-depth"].as_i64(),
                Some(0),
                "{} / {}",
                job.file,
                job.id
            );
        }
    }
    assert_eq!(found, 7, "all but `pr` and `settings`");
    Ok(())
}
