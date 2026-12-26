//! `motion eval imitation` on the real binary, in a temporary git repository with a space in its
//! path that holds the body, the ten scenes, the plan and the results of R1.
//!
//! No motion data is needed: `data/` is the synthetic walk and punch of `tests/fixtures/
//! imitation-data`, and the run folder is `tests/fixtures/imitation-run`, whose policy is trained
//! for four tiny iterations only. So the numbers here say nothing about R3.
//!
//! One test plays the scenes at their full length and checks everything about that one file, since
//! every test is a process of its own under nextest and cannot share it. The others cut the scenes
//! short, or are refused before the first step.

#![cfg(test)]

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use motion_formats::conditions::ConditionValue;
use motion_formats::results::{self, Question, Results};

#[path = "eval_imitation/driven.rs"]
mod driven;
#[path = "eval_imitation/full.rs"]
mod full;
#[path = "eval_imitation/repo.rs"]
mod repo;

use repo::{Repo, group, number, single, stderr, succeeded, text};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

const FIXED: [&str; 10] = [
    "walk-bumps-1",
    "walk-bumps-2",
    "walk-bumps-3",
    "walk-bumps-4",
    "walk-bumps-5",
    "walk-flat",
    "walk-shoves-1",
    "walk-shoves-2",
    "walk-shoves-3",
    "walk-punch",
];

/// What the log says right before the first step.
const PLAYING: &str = "playing 90 episodes";

/// Lets go when the command has made its first recording.
fn wait_for(folder: &Path, child: &mut Child) -> TestResult {
    while !folder.exists() {
        assert!(child.try_wait()?.is_none(), "it ended without a recording");
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

// AC: MP-10.3
#[test]
fn a_full_evaluation_has_every_group_and_recordings_that_measure_to_the_same_bits() -> TestResult {
    let repo = Repo::new()?;
    let output = repo.eval("r3.json", &["--threads", "4", "--record", "runs/rec"])?;
    succeeded(&output);
    assert!(stderr(&output).contains(PLAYING), "{}", stderr(&output));
    let results = repo.results("r3.json")?;
    assert_eq!(results.question, Some(Question::R3));
    full::check(&results, &repo)
}

// AC: MP-10.3
#[test]
fn one_and_four_threads_write_the_same_but_for_the_command() -> TestResult {
    let repo = Repo::short()?;
    succeeded(&repo.eval("one.json", &["--threads", "1"])?);
    succeeded(&repo.eval("four.json", &["--threads", "4"])?);
    let (one, four) = (repo.results("one.json")?, repo.results("four.json")?);
    assert_ne!(one.command, four.command);
    let four = Results {
        command: one.command.clone(),
        ..four
    };
    // The texts, so that the bits of every number are compared.
    assert_eq!(results::save(&one)?, results::save(&four)?);
    Ok(())
}

// AC: MP-10.3
#[test]
fn the_newest_passed_checkpoint_is_played_and_none_passed_is_said() -> TestResult {
    let repo = Repo::short()?;
    // Level 2 takes the helper away, so that the two levels can be told apart.
    let level_2 = "ground_height = [0.0, 0.025]\nhelper_factor = ";
    let (whole, none) = (format!("{level_2}1.0"), format!("{level_2}0.0"));
    repo.edit("runs/imitation/config.toml", &whole, &none)?;
    let played = |out: &str, more: &[&str]| -> ResultOf<(Results, String)> {
        let output = repo.eval(out, more)?;
        succeeded(&output);
        Ok((repo.results(out)?, stderr(&output)))
    };
    let warning = "was not passed";
    let assert_played = |results: &Results, iteration: f64, passed: f64, rule: &str| {
        let level = single(results, "level");
        // Checkpoint 2 is of level 1 and 4 of level 2.
        assert!((level.value - iteration / 2.0).abs() < 1e-12);
        let factor = if iteration > 2.0 { 0.0 } else { 1.0 };
        assert!((single(results, "helper_factor").value - factor).abs() < 1e-12);
        let is_helped = |controller| {
            let values = group(results, controller, "generated-shoves");
            number(&values, "helper_share").is_some_and(|share| share > 0.0)
        };
        assert_eq!(is_helped("policy"), factor > 0.0);
        assert!(
            is_helped("r1_best"),
            "R1's setting does not depend on the level"
        );
        let given = level.conditions.as_ref().and_then(|c| c.get("checkpoint"));
        assert_eq!(given, Some(&ConditionValue::Number(iteration)));
        assert_eq!(text(level, "checkpoint_rule"), Some(rule));
        assert!((single(results, "level_passed").value - passed).abs() < 1e-12);
    };
    repo.not_passed("000004")?;
    let (results, log) = played("passed.json", &[])?;
    assert_played(&results, 2.0, 1.0, "newest passed");
    assert!(!log.contains(warning), "{log}");
    let (results, log) = played("named.json", &["--checkpoint", "4"])?;
    assert_played(&results, 4.0, 0.0, "named");
    assert!(log.contains(warning), "{log}");
    repo.not_passed("000002")?;
    let (results, log) = played("none.json", &[])?;
    assert_played(&results, 4.0, 0.0, "newest, none passed");
    assert!(log.contains(warning), "{log}");
    Ok(())
}

// AC: MP-10.3
#[test]
fn the_doll_is_driven_by_the_policy_of_the_chosen_checkpoint() -> TestResult {
    let repo = Repo::short()?;
    let mut values = Vec::new();
    for iteration in [2, 4] {
        let (named, folder) = (iteration.to_string(), format!("runs/rec-{iteration}"));
        let out = format!("{iteration}.json");
        succeeded(&repo.eval(&out, &["--checkpoint", &named, "--record", &folder])?);
        let results = repo.results(&out)?;
        values.push(full::bits(&group(&results, "policy", "generated-shoves")));
    }
    // Both levels have the same helper, so only the weights differ.
    assert_ne!(values[0], values[1]);
    driven::check(&repo, "runs/rec-2", 2, 1)?;
    driven::check(&repo, "runs/rec-4", 4, 2)
}

/// Runs the command with `--record`: it must fail with `words` before the first step and write
/// nothing.
fn assert_refused(repo: &Repo, more: &[&str], words: &[&str]) -> TestResult {
    let args = [&["--record", "runs/new/rec"], more].concat();
    let output = repo.eval("r3.json", &args)?;
    let log = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{log}");
    for word in words {
        assert!(log.contains(word), "no {word:?} in: {log}");
    }
    assert!(!log.contains("playing"), "{log}");
    assert!(!repo.path("runs/new").exists());
    assert!(!repo.path("r3.json").exists());
    Ok(())
}

// AC: MP-10.3
#[test]
fn an_existing_output_is_kept_and_nothing_is_played() -> TestResult {
    let repo = Repo::new()?;
    fs::write(repo.path("there.json"), b"keep\r\nthis")?;
    let output = repo.eval("there.json", &[])?;
    assert_eq!(output.status.code(), Some(1));
    let log = stderr(&output);
    assert!(
        log.contains("--out") && log.contains("exists already"),
        "{log}"
    );
    assert!(!log.contains("playing"), "{log}");
    assert_eq!(fs::read(repo.path("there.json"))?, b"keep\r\nthis");

    let recording = repo.path("runs/rec/walk-flat.episode.msgpack");
    fs::create_dir_all(repo.path("runs/rec"))?;
    fs::write(&recording, b"old")?;
    let output = repo.eval("r3.json", &["--record", "runs/rec"])?;
    assert_eq!(output.status.code(), Some(1));
    let log = stderr(&output);
    assert!(log.contains("walk-flat.episode.msgpack"), "{log}");
    assert!(!log.contains("playing"), "{log}");
    assert_eq!(fs::read(&recording)?, b"old");
    assert_eq!(fs::read_dir(repo.path("runs/rec"))?.count(), 1);
    assert!(!repo.path("r3.json").exists());
    Ok(())
}

// AC: MP-10.3
#[test]
fn a_changed_clip_or_body_is_refused() -> TestResult {
    let repo = Repo::new()?;
    let clip = "data/clips/walk.clip.json";
    let before = fs::read(repo.path(clip))?;
    // One more line end: the same clip in other bytes.
    fs::write(repo.path(clip), [before.as_slice(), b"\n"].concat())?;
    let hash = "74c7f0a1c17d2c65b972ba457858bfb1b08debc4d5389fdbeb39c7076957b6bf";
    assert_refused(&repo, &[], &["walk.clip.json", hash])?;
    fs::write(repo.path(clip), before)?;
    let body = "bodies/human.body.ron";
    let text = fs::read_to_string(repo.path(body))?;
    fs::write(repo.path(body), text + "// edited\n")?;
    let hash = "0dfbcb206668c9bd42dd24627d925d9e38974f1aec93bafe152d06296635adfe";
    assert_refused(&repo, &[], &["human.body.ron", hash])
}

// AC: MP-10.3
#[test]
fn a_missing_scene_or_checkpoint_is_refused_by_name() -> TestResult {
    let repo = Repo::new()?;
    assert_refused(&repo, &["--checkpoint", "3"], &["iteration 3", "2, 4"])?;
    fs::remove_file(repo.scene_file("walk-punch"))?;
    assert_refused(&repo, &[], &["walk-punch.scene.ron"])
}

// AC: MP-10.3
#[test]
fn results_of_r1_that_cannot_be_used_are_refused() -> TestResult {
    let repo = Repo::new()?;
    assert_refused(&repo, &["--r1", "none.json"], &["none.json"])?;
    let mut r1 = repo.results("docs/results/r1.json")?;
    for measure in r1.values.iter_mut().filter(|m| m.name == "falls") {
        measure.value = 1.0;
    }
    fs::write(repo.path("fell.json"), results::save(&r1)?)?;
    let words = ["fell.json", "no setting of the grid stays up"];
    assert_refused(&repo, &["--r1", "fell.json"], &words)?;
    let name = "docs/results/r1.json";
    repo.edit(name, "\"solver_iterations\": 8", "\"solver_iterations\": 4")?;
    assert_refused(&repo, &[], &["r1.json", "solver_iterations"])
}

// AC: MP-10.3
#[test]
fn recordings_are_removed_when_the_results_cannot_be_written() -> TestResult {
    let repo = Repo::short()?;
    // The file appears while the episodes run, after the check of `--out`.
    let (out, record) = (repo.path("r3.json"), repo.path("runs/new/rec"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_motion"))
        .current_dir(repo.root())
        .args(["eval", "imitation", "--run", "runs/imitation"])
        .args([
            "--threads",
            "1",
            "--out",
            "r3.json",
            "--record",
            "runs/new/rec",
        ])
        .stderr(Stdio::null())
        .spawn()?;
    wait_for(&record, &mut child)?;
    fs::write(&out, b"mine")?;
    assert_eq!(child.wait()?.code(), Some(1));
    assert_eq!(fs::read(&out)?, b"mine");
    assert!(!repo.path("runs/new").exists());
    Ok(())
}
