//! The jobs that are not required: Windows and macOS, and the check of the GitHub settings.

use yaml_rust2::Yaml;

use crate::support::{
    CACHED_XTASK, PLATFORMS, SETTINGS, TestResult, USES_XTASK, entries, job, jobs, keys, parse,
};

/// The checks that can differ from Linux.
const OS_CHECKS: &str = "clippy,test,python";

/// Asserts that the schedule of a workflow is one run a week, on one day.
fn assert_weekly(on: &Yaml) -> TestResult {
    let schedule = on["schedule"].as_vec().ok_or("no schedule")?;
    assert_eq!(schedule.len(), 1);
    let cron = schedule[0]["cron"].as_str().ok_or("no cron")?;
    let fields: Vec<&str> = cron.split(' ').collect();
    assert_eq!(fields[2..], ["*", "*", "1"], "{cron}");
    Ok(())
}

// AC: MP-00.1
#[test]
fn platforms_runs_for_every_pull_request_weekly_and_on_demand() -> TestResult {
    let on = &parse(PLATFORMS)?["on"];
    assert_eq!(keys(on)?, ["pull_request", "schedule", "workflow_dispatch"]);
    assert_eq!(on["pull_request"], Yaml::Null);
    assert_weekly(on)
}

// AC: MP-00.1
#[test]
fn select_asks_whether_the_change_needs_the_os_jobs() -> TestResult {
    let ids: Vec<String> = jobs(PLATFORMS)?.into_iter().map(|job| job.id).collect();
    assert_eq!(ids, ["select", "windows", "macos"]);
    let select = job(PLATFORMS, "select")?;
    assert_eq!(select.node["runs-on"].as_str(), Some("ubuntu-latest"));
    assert_eq!(
        entries(&select.node["outputs"])?,
        [(
            "needed".to_owned(),
            "${{ steps.needs.outputs.needed }}".to_owned()
        )]
    );
    select.step_using(USES_XTASK)?;
    let last = select.steps()?.last().ok_or("no steps")?;
    assert_eq!(last["id"].as_str(), Some("needs"));
    assert_eq!(
        last["run"].as_str(),
        Some(format!("{CACHED_XTASK}needs {OS_CHECKS}").as_str())
    );
    Ok(())
}

// AC: MP-00.1, MP-00.3
#[test]
fn windows_and_macos_run_the_gate_when_the_change_needs_it() -> TestResult {
    for (id, runner) in [("windows", "windows-latest"), ("macos", "macos-latest")] {
        let job = job(PLATFORMS, id)?;
        assert_eq!(job.node["runs-on"].as_str(), Some(runner));
        assert_eq!(job.node["needs"].as_str(), Some("select"), "{id}");
        assert_eq!(
            job.node["if"].as_str(),
            Some("needs.select.outputs.needed == 'true'"),
            "{id}"
        );
        // Through cargo: on Windows the binary has another name.
        assert_eq!(
            job.commands()?,
            [format!("cargo xtask gate --only {OS_CHECKS}")],
            "{id}"
        );
        // The default shell of Windows runners splits an argument at its commas.
        let last = job.steps()?.last().ok_or("no steps")?;
        assert_eq!(last["shell"].as_str(), Some("bash"), "{id}");
    }
    Ok(())
}

// AC: MP-00.2
#[test]
fn settings_compares_github_with_the_gate_weekly() -> TestResult {
    let on = &parse(SETTINGS)?["on"];
    assert_eq!(keys(on)?, ["schedule", "workflow_dispatch"]);
    assert_weekly(on)?;
    let ids: Vec<String> = jobs(SETTINGS)?.into_iter().map(|job| job.id).collect();
    assert_eq!(ids, ["settings"]);
    // `check` only reads; `apply` is for a person.
    assert_eq!(
        job(SETTINGS, "settings")?.commands()?,
        [format!("{CACHED_XTASK}github check")]
    );
    Ok(())
}
