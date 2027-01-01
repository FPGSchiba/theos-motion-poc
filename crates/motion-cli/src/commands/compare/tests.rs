//! What happens between the check of the files and the writing, which no test of the binary can
//! reach. The inputs are the synthetic ones of `tests/compare`.

use std::fs;
use std::path::Path;

use clap::{Args as _, FromArgMatches as _};
use motion_compare::recordings::file_name;

use super::*;
use inputs::{P08, P10, write_inputs};

#[path = "../../../../motion-compare/tests/compare/support/episodes.rs"]
mod episodes;
#[path = "../../../tests/compare/inputs.rs"]
mod inputs;
mod look;
#[path = "../../../../motion-compare/tests/compare/support/results.rs"]
mod results;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The options of a run on the inputs below `root`.
fn args(root: &Path) -> Result<Args, clap::Error> {
    let options = [
        ("--r1", "docs/results/r1.json"),
        ("--r2", "docs/results/r2.json"),
        ("--r3", "docs/results/r3.json"),
        ("--p08", P08),
        ("--p10", P10),
        ("--rrd", "runs/comparison"),
        ("--out", "docs/results/comparison.json"),
        ("--answer", "docs/results/answer.md"),
    ];
    let mut line = vec!["compare".into()];
    for (option, path) in options {
        line.push(option.into());
        line.push(root.join(path).into_os_string());
    }
    let command = Args::augment_args(clap::Command::new("compare"));
    Args::from_arg_matches(&command.try_get_matches_from(line)?)
}

// AC: MP-11.1
#[test]
fn a_recording_that_changed_since_it_was_checked_is_not_shown() -> TestResult {
    let root = tempfile::tempdir()?;
    write_inputs(root.path())?;
    let (_, scenes) = args(root.path())?.sides.load()?;
    assert_eq!(scenes.len(), 10);
    for scene in &scenes {
        let name = file_name(scene.pair.scene());
        for (folder, other) in [(P08, P10), (P10, P08)] {
            scene.titled()?;
            let path = root.path().join(folder).join(&name);
            let checked = fs::read(&path)?;
            // Another whole recording, as a second run would leave it.
            fs::copy(root.path().join(other).join(&name), &path)?;
            let error = scene.titled().expect_err("it changed").to_string();
            assert!(error.contains(&path.display().to_string()), "{error}");
            assert!(error.contains("changed since it was checked"), "{error}");
            fs::remove_file(&path)?;
            let error = scene.titled().expect_err("it is gone").to_string();
            assert!(error.contains(&path.display().to_string()), "{error}");
            fs::write(&path, checked)?;
        }
    }
    Ok(())
}

// AC: MP-11.1
// AC: MP-11.2
#[test]
fn a_page_that_cannot_be_written_beside_a_new_report_says_so() -> TestResult {
    let root = tempfile::tempdir()?;
    write_inputs(root.path())?;
    let args = args(root.path())?;
    let targets = Targets::of(&args)?;
    let (text, _) = report(&args)?;
    // Comes between the check and the writing. No file can be renamed to it.
    fs::create_dir(&targets.answer.path)?;
    fs::write(targets.answer.path.join("inside"), "keep")?;

    let error = targets.write(&[], &text).expect_err("no page");

    let message = format!("{error:#}");
    for words in [
        "comparison.json is written",
        "answer.md is still as it was",
        "run the command again",
        "cannot write",
    ] {
        assert!(message.contains(words), "`{words}` is not in: {message}");
    }
    assert_eq!(fs::read_to_string(&targets.out.path)?, text);
    Ok(())
}
