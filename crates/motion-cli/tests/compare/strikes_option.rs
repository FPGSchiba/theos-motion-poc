//! `motion compare --r4`, on a synthetic file: nothing in it was measured.

use motion_compare::answer::answer;
use motion_formats::conditions::ConditionValue;
use motion_formats::results;

use crate::repo::{Repo, stderr, succeeded};
use crate::strikes::r4;
use crate::{PAGE, REPORT, TestResult};

const R4: &str = "docs/results/r4.json";

// AC: MP-12.2
#[test]
fn the_measures_of_r4_are_judged_when_its_file_is_given() -> TestResult {
    let repo = Repo::new()?;
    repo.write(R4, &results::save(&r4())?)?;

    let output = repo.compare(&["--r4", R4])?;

    succeeded(&output);
    // R4 is no part of the answer, which is open without a judgement of the scenes.
    assert!(stderr(&output).contains("the answer is `open`"));
    let report = repo.results(REPORT)?;
    assert_eq!(report.seeds, [0, 3, 8, 70, 71, 90, 12_000]);
    let question = ConditionValue::Text("R4".to_owned());
    let of_r4 = report.values.iter().filter(|value| {
        let conditions = value.conditions.as_ref();
        conditions.and_then(|all| all.get("question")) == Some(&question)
    });
    let names: Vec<_> = of_r4.map(|value| value.name.as_str()).collect();
    let needed = [
        "strikes_on_target",
        "strikes_on_time",
        "peak_limb_speed_spread",
        "level",
        "helper_factor",
        "source_values",
    ];
    assert_eq!(names, needed);
    let page = repo.read(PAGE)?;
    assert_eq!(page, answer(&report)?);
    assert!(page.contains("| docs/results/r4.json | R4 |"), "{page}");
    Ok(())
}

// AC: MP-12.2
#[test]
fn a_file_of_r4_that_is_not_given_changes_nothing() -> TestResult {
    let repo = Repo::new()?;
    succeeded(&repo.compare(&[])?);
    let before = [repo.read(REPORT)?, repo.read(PAGE)?];
    repo.write(R4, &results::save(&r4())?)?;

    let output = repo.compare(&[])?;

    succeeded(&output);
    assert_eq!([repo.read(REPORT)?, repo.read(PAGE)?], before);
    assert!(!before[0].contains("R4"));
    assert!(before[1].contains("not measured (P12, optional)"));
    Ok(())
}
