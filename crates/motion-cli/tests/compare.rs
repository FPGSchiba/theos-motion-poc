//! `motion compare` on the real binary, in a temporary git repository with a space in its path.
//!
//! The results files and the recordings are synthetic, those of the tests of `motion-compare`:
//! nothing in them was measured.

#![cfg(test)]

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use motion_compare::answer::{FIRST_LINE, answer};
use motion_compare::recordings::FIXED_SCENES;
use motion_compare::report::is_report;
use re_log_encoding::Decoder;
use rerun::StoreKind;
use rerun::components::Text;
use rerun::log::{Chunk, LogMsg};

#[path = "../../motion-compare/tests/compare/support/episodes.rs"]
mod episodes;
#[path = "compare/refused.rs"]
mod refused;
#[path = "compare/repo.rs"]
mod repo;
#[path = "../../motion-compare/tests/compare/support/results.rs"]
mod results;

use repo::{P08, Repo, stderr, succeeded};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

const REPORT: &str = "docs/results/comparison.json";
const PAGE: &str = "docs/results/answer.md";
const PAIRS: &str = "runs/comparison";

/// The names of the 3D views of an `.rrd`, sorted.
fn views(rrd: &Path) -> ResultOf<Vec<String>> {
    let mut found = Vec::new();
    for message in Decoder::<LogMsg>::decode_eager(BufReader::new(File::open(rrd)?))? {
        let LogMsg::ArrowMsg(store, message) = message? else {
            continue;
        };
        if store.kind() != StoreKind::Blueprint {
            continue;
        }
        let chunk = Chunk::from_arrow_msg(&message)?;
        let texts = |component: &'static str| -> Vec<String> {
            chunk
                .iter_component::<Text>(component.into())
                .flat_map(|texts| texts.as_slice().to_vec())
                .map(|text| text.to_string())
                .collect()
        };
        if texts("ViewBlueprint:class_identifier").contains(&"3D".to_owned()) {
            found.extend(texts("ViewBlueprint:display_name"));
        }
    }
    found.sort();
    Ok(found)
}

fn names_in(folder: &Path) -> std::io::Result<BTreeSet<OsString>> {
    fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect()
}

/// That each of the ten scenes, and nothing else, has a recording with both sides by name.
fn assert_pairs(repo: &Repo) -> TestResult {
    let pairs = repo.path(PAIRS);
    let expected = FIXED_SCENES.map(|scene| format!("{scene}.rrd"));
    let names: BTreeSet<_> = expected.iter().map(OsString::from).collect();
    assert_eq!(names_in(&pairs)?, names);
    for name in &expected {
        let views = views(&pairs.join(name))?;
        assert_eq!(views, ["A: P08, no learning", "B: P10, learned"], "{name}");
    }
    Ok(())
}

// AC: MP-11.1
// AC: MP-11.2
#[test]
fn the_first_run_writes_the_report_the_page_and_the_pairs() -> TestResult {
    let repo = Repo::new()?;
    // What else lies in a folder of recordings does not matter.
    repo.write(&format!("{P08}/walk-back.episode.msgpack"), "no episode")?;

    let output = repo.compare(&[])?;

    succeeded(&output);
    let log = stderr(&output);
    for words in [
        "docs/results/look.json is not there",
        "the preference is open",
        "the answer is `open`",
        "comparison.json",
        "answer.md",
        "10 pairs",
    ] {
        assert!(log.contains(words), "`{words}` is not in: {log}");
    }
    let report = repo.results(REPORT)?;
    assert!(is_report(&report));
    assert_eq!(report.command, "motion compare");
    assert_eq!(report.seeds, [0, 3, 8, 70, 71, 90]);
    assert_eq!(repo.read(PAGE)?, answer(&report)?);
    let expected = [
        "answer.md",
        "comparison.json",
        "r1.json",
        "r2.json",
        "r3.json",
    ];
    let expected: BTreeSet<_> = expected.into_iter().map(OsString::from).collect();
    assert_eq!(names_in(&repo.path("docs/results"))?, expected);
    assert_pairs(&repo)
}

// AC: MP-11.2
#[test]
fn the_page_names_the_files_as_given_and_their_commands() -> TestResult {
    let repo = Repo::new()?;
    succeeded(&repo.compare(&[])?);
    let page = repo.read(PAGE)?;
    let command = repo.results("docs/results/r1.json")?.command;
    let row = format!("| docs/results/r1.json | R1 | {command} |");
    assert!(page.contains(&row), "`{row}` is not in: {page}");
    Ok(())
}

// AC: MP-11.1
// AC: MP-11.2
#[test]
fn a_second_run_after_the_judgement_replaces_everything() -> TestResult {
    let repo = Repo::with_old()?;
    // As git may check it out on Windows.
    let old = repo.read(PAGE)?.replace('\n', "\r\n");
    assert!(old.starts_with(&format!("{FIRST_LINE}\r\n")));
    repo.write(PAGE, &old)?;
    repo.write_look("docs/results/look.json")?;
    let before: BTreeSet<_> = repo.everything()?.into_keys().collect();

    let output = repo.compare(&[])?;

    succeeded(&output);
    let log = stderr(&output);
    assert!(!log.contains("the preference is open"), "{log}");
    assert!(log.contains("the answer is `yes`"), "{log}");
    let after: BTreeSet<_> = repo.everything()?.into_keys().collect();
    assert_eq!(after, before);
    let report = repo.results(REPORT)?;
    let sources = report.values.iter().filter(|v| v.name == "source_values");
    assert_eq!(sources.count(), 4);
    assert_eq!(repo.read(PAGE)?, answer(&report)?);
    assert_pairs(&repo)
}

// AC: MP-11.1
#[test]
fn every_path_can_be_given() -> TestResult {
    let repo = Repo::new()?;
    fs::create_dir(repo.path("my pages"))?;
    repo.write_look("my look.json")?;
    let args = [
        ["--look", "my look.json"],
        ["--out", "my pages/report.json"],
        ["--answer", "my pages/page.md"],
        ["--rrd", "new/my pairs"],
    ];

    let output = repo.compare(args.as_flattened())?;

    succeeded(&output);
    let report = repo.results("my pages/report.json")?;
    assert_eq!(repo.read("my pages/page.md")?, answer(&report)?);
    assert_eq!(names_in(&repo.path("new/my pairs"))?.len(), 10);
    assert!(!repo.path(REPORT).exists());
    assert!(!repo.path(PAIRS).exists());
    Ok(())
}
