//! The required jobs: `ci`, `pr` and `approval`.

use std::collections::{BTreeMap, BTreeSet};

use xtask::gate::PR_CHECKS;
use xtask::github::settings::Desired;
use xtask::markdown;
use xtask::tools::{Tool, needed_by_all};
use xtask::verdict::{Check, GATE_ORDER};
use yaml_rust2::Yaml;

use crate::support::{
    APPROVAL, CACHED_XTASK, CI, PR, TestResult, USES_SETUP, USES_XTASK, all_jobs, checks, entries,
    gate_checks, job, jobs, keys, parse, read, required_jobs, root, strings,
};

/// The condition of the steps of `python` that install uv.
const PYTHON_NEEDED: &str = "steps.needs.outputs.needed == 'true'";

/// The condition of the second checkout of `approval`: the base commit has no gate.
const BASE_HAS_NO_GATE: &str = "hashFiles('xtask/Cargo.toml') == ''";

// AC: MP-00.1
#[test]
fn ci_runs_on_linux_for_every_pull_request_and_push_to_main() -> TestResult {
    let workflow = parse(CI)?;
    let on = &workflow["on"];
    assert_eq!(keys(on)?, ["pull_request", "push", "workflow_dispatch"]);
    // No filter: a pull request that did not start a required job could never be merged.
    assert_eq!(on["pull_request"], Yaml::Null);
    assert_eq!(keys(&on["push"])?, ["branches"]);
    assert_eq!(strings(&on["push"]["branches"])?, ["main"]);
    for job in required_jobs()? {
        assert_eq!(
            job.node["runs-on"].as_str(),
            Some("ubuntu-latest"),
            "{}",
            job.id
        );
    }
    Ok(())
}

// AC: MP-00.1, MP-00.3
#[test]
fn ci_jobs_run_the_gate_and_cover_every_check_once() -> TestResult {
    let mut commands = Vec::new();
    let mut covered = Vec::new();
    for job in jobs(CI)? {
        let command = job.verdict_command()?.to_owned();
        let checks = gate_checks(&command)?.ok_or("not a run of the gate")?;
        covered.extend(checks.into_iter().filter(|check| *check != Check::Tools));
        commands.push((job.id, command));
    }
    let expected = [
        ("gate", "cargo xtask gate --skip test,python".to_owned()),
        ("test", "cargo xtask gate --only test".to_owned()),
        ("python", format!("{CACHED_XTASK}gate --only python")),
    ]
    .map(|(id, command)| (id.to_owned(), command));
    assert_eq!(commands, expected);

    let position = |check: &Check| GATE_ORDER.iter().position(|other| other == check);
    covered.sort_by_key(position);
    assert_eq!(covered, GATE_ORDER[1..]);
    assert_eq!(GATE_ORDER[0], Check::Tools);
    Ok(())
}

/// The job that runs each check, read from the workflows. `tools` opens every run of the gate; it
/// counts as a check of `gate`.
fn job_of_each_check() -> TestResult<BTreeMap<String, String>> {
    let mut found = BTreeMap::from([(Check::Tools.name().to_owned(), "gate".to_owned())]);
    for job in required_jobs()? {
        let command = job.verdict_command()?;
        let checks = if let Some(checks) = gate_checks(command)? {
            checks
        } else if command == format!("{CACHED_XTASK}pr") {
            PR_CHECKS.to_vec()
        } else if command == format!("{CACHED_XTASK}approval") {
            vec![Check::Approval]
        } else {
            return Err(format!("{} runs an unknown command", job.id).into());
        };
        for check in checks.into_iter().filter(|check| *check != Check::Tools) {
            found.insert(check.name().to_owned(), job.id.clone());
        }
    }
    Ok(found)
}

// AC: MP-00.2
#[test]
fn every_check_of_the_gate_document_runs_in_the_job_it_names() -> TestResult {
    let document = read("docs/gate.md")?;
    let sections = markdown::sections(&document, 2);
    let section = sections
        .iter()
        .find(|section| section.heading.text.starts_with("1."))
        .ok_or("docs/gate.md has no section 1")?;
    let tables = markdown::tables(section.body);
    let table = tables.first().ok_or("section 1 has no table")?;
    let mut documented = BTreeMap::new();
    for row in &table.rows {
        let [check, job, ..] = &row[..] else {
            return Err("a row has fewer than two cells".into());
        };
        documented.insert(check.trim().to_owned(), job.trim().to_owned());
    }
    // P01 builds this check.
    documented.remove("results");

    let mut running = job_of_each_check()?;
    if !documented.contains_key(Check::Tools.name()) {
        running.remove(Check::Tools.name());
    }
    assert_eq!(documented, running);
    Ok(())
}

// AC: MP-00.2
#[test]
fn the_required_checks_of_main_are_the_jobs_that_run_the_checks() -> TestResult {
    let required = Desired::load(&root()?)?.required_contexts()?;
    let jobs: BTreeSet<String> = required_jobs()?.into_iter().map(|job| job.id).collect();
    assert_eq!(required, jobs);
    let running: BTreeSet<String> = job_of_each_check()?.into_values().collect();
    assert_eq!(required, running);
    Ok(())
}

// AC: MP-00.3
#[test]
fn every_job_that_sets_up_installs_the_tools_of_its_checks() -> TestResult {
    let mut seen = 0;
    for job in all_jobs()? {
        let Some(running) = gate_checks(job.verdict_command()?)? else {
            continue;
        };
        if job.steps_using(USES_SETUP)?.is_empty() {
            // `python` installs uv itself: the next test.
            assert_eq!(needed_by_all(&running), [Tool::Uv], "{}", job.id);
            continue;
        }
        let named = job.step_using(USES_SETUP)?["with"]["checks"]
            .as_str()
            .ok_or_else(|| format!("{} names no checks", job.id))?;
        assert_eq!(
            needed_by_all(&checks(named)?),
            needed_by_all(&running),
            "{}",
            job.id
        );
        seen += 1;
    }
    assert_eq!(seen, 4, "gate, test, windows and macos");
    Ok(())
}

// AC: MP-00.2, MP-00.3
#[test]
fn python_installs_uv_only_when_needed_and_always_runs_the_check() -> TestResult {
    let python = job(CI, "python")?;
    let steps = python.steps()?;
    assert_eq!(steps.len(), 6);
    assert_eq!(steps[1]["uses"].as_str(), Some(USES_XTASK));
    assert_eq!(steps[2]["id"].as_str(), Some("needs"));
    assert_eq!(
        steps[2]["run"].as_str(),
        Some(format!("{CACHED_XTASK}needs python").as_str())
    );
    assert_eq!(steps[3]["id"].as_str(), Some("uv"));
    let pin = steps[3]["run"].as_str().ok_or("no command")?;
    assert!(
        pin.contains(&format!("{CACHED_XTASK}tools --print-pin uv")),
        "{pin}"
    );
    assert_eq!(
        steps[4]["with"]["version"].as_str(),
        Some("${{ steps.uv.outputs.version }}")
    );
    let conditions: Vec<Option<&str>> = steps.iter().map(|step| step["if"].as_str()).collect();
    let needed = Some(PYTHON_NEEDED);
    assert_eq!(conditions, [None, None, None, needed, needed, None]);
    Ok(())
}

/// What a pull request can do that changes its title or its description.
const PR_TYPES: [&str; 4] = ["opened", "edited", "synchronize", "reopened"];

// AC: MP-00.2
#[test]
fn pr_runs_again_when_the_title_or_the_description_changes() -> TestResult {
    let workflow = parse(PR)?;
    assert_eq!(keys(&workflow["on"])?, ["pull_request"]);
    assert_eq!(strings(&workflow["on"]["pull_request"]["types"])?, PR_TYPES);
    Ok(())
}

// AC: MP-00.4
#[test]
fn approval_runs_again_when_a_label_changes() -> TestResult {
    let workflow = parse(APPROVAL)?;
    assert_eq!(keys(&workflow["on"])?, ["pull_request"]);
    let types = strings(&workflow["on"]["pull_request"]["types"])?;
    assert_eq!(types[..4], PR_TYPES);
    assert_eq!(types[4..], ["labeled", "unlabeled"]);
    Ok(())
}

// AC: MP-00.4
#[test]
fn approval_runs_the_gate_of_the_base_commit() -> TestResult {
    let approval = job(APPROVAL, "approval")?;
    let steps = approval.steps()?;
    assert_eq!(steps.len(), 4);
    let checkouts = approval.steps_using("actions/checkout")?;
    assert_eq!(checkouts, [&steps[0], &steps[1]]);
    let refs: Vec<_> = checkouts
        .iter()
        .map(|step| step["with"]["ref"].as_str())
        .collect();
    assert_eq!(
        refs,
        [
            Some("${{ github.event.pull_request.base.sha }}"),
            Some("${{ github.event.pull_request.head.sha }}"),
        ]
    );
    // Both are the whole workspace: a second folder would leave the base's gate beside the head's.
    for step in checkouts {
        assert!(step["with"]["path"].is_badvalue());
    }
    assert_eq!(steps[2]["uses"].as_str(), Some(USES_XTASK));
    // Only the checkout of the head depends on something, and that is what the base contains.
    let conditions: Vec<_> = steps.iter().map(|step| step["if"].as_str()).collect();
    assert_eq!(conditions, [None, Some(BASE_HAS_NO_GATE), None, None]);
    Ok(())
}

// AC: MP-00.4
#[test]
fn a_newer_run_cancels_the_older_one_except_for_approval() -> TestResult {
    let number = "${{ github.workflow }}-${{ github.event.pull_request.number }}";
    let number_or_run =
        "${{ github.workflow }}-${{ github.event.pull_request.number || github.run_id }}";
    for (file, group, cancels) in [
        (CI, number_or_run, "true"),
        (crate::support::PLATFORMS, number_or_run, "true"),
        (PR, number, "true"),
        // A run that is cut off could have changed one label and not the other. A run that still
        // waits can be replaced by a newer event, which fails closed: Jann adds the label again.
        (APPROVAL, number, "false"),
    ] {
        let expected = [("group", group), ("cancel-in-progress", cancels)]
            .map(|(key, value)| (key.to_owned(), value.to_owned()));
        assert_eq!(entries(&parse(file)?["concurrency"])?, expected, "{file}");
    }
    Ok(())
}
