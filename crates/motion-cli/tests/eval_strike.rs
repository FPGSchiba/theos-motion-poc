//! `motion eval strike` on the real binary, in a temporary git repository with a space in its path
//! that holds the body, the plan and the results of R1.
//!
//! No motion data is needed: `data/` is the synthetic walk and punch of `tests/fixtures/
//! imitation-data`, and the run folder is `tests/fixtures/strike-run`, whose policy is trained for
//! four tiny iterations only. So the numbers here say nothing about R4.
//!
//! The 100 strikes are constants, so every test that plays plays all of them. One test checks
//! everything about one file, since every test is a process of its own under nextest and cannot share
//! it.

#![cfg(test)]

use std::fs;
use std::process::{Command, Stdio};
use std::time::Duration;

use motion_drive::clips::sha256_hex;
use motion_formats::conditions::ConditionValue;
use motion_formats::results::{self, Question, Results};

#[path = "eval_strike/full.rs"]
mod full;
#[path = "eval_strike/repo.rs"]
mod repo;

use repo::{Repo, bits, group, number, single, stderr, succeeded, text};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

/// What the log says right before the first step.
const PLAYING: &str = "playing 200 episodes";

// AC: MP-12.2
#[test]
fn a_full_evaluation_has_every_value_and_recordings_that_measure_to_the_same_bits() -> TestResult {
    let repo = Repo::new()?;
    let output = repo.eval("r4.json", &["--threads", "4", "--record", "runs/rec"])?;
    succeeded(&output);
    assert!(stderr(&output).contains(PLAYING), "{}", stderr(&output));
    let results = repo.results("r4.json")?;
    assert_eq!(results.question, Some(Question::R4));
    full::check(&results, &repo)
}

// AC: MP-12.2
#[test]
fn one_and_four_threads_write_the_same_but_for_the_command() -> TestResult {
    let repo = Repo::new()?;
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

// AC: MP-12.2
#[test]
fn the_newest_passed_checkpoint_is_played_and_none_passed_is_said() -> TestResult {
    let repo = Repo::new()?;
    let played = |out: &str, more: &[&str]| -> ResultOf<(Results, String)> {
        let output = repo.eval(out, more)?;
        succeeded(&output);
        Ok((repo.results(out)?, stderr(&output)))
    };
    // Both levels have the whole helper here, so only the weights of the two checkpoints differ.
    let (newest, _) = played("newest.json", &[])?;
    let (older, _) = played("older.json", &["--checkpoint", "2"])?;
    let of = |results: &Results, controller| bits(group(results, controller, None));
    assert_ne!(of(&newest, "policy"), of(&older, "policy"));
    assert_eq!(of(&newest, "no_learning"), of(&older, "no_learning"));

    // From here on level 2 takes the helper away, so that the two levels can be told apart.
    let level = "[[env.args.settings.levels]]\nhelper_factor = ";
    let config = "runs/strike/config.toml";
    let last = |factor: &str| format!("{level}{factor}\n\n[train]");
    repo.edit(config, &last("1.0"), &last("0.0"))?;
    let assert_played = |results: &Results, iteration: f64, passed: f64, rule: &str| {
        let level = single(results, "level");
        // Checkpoint 2 is of level 1 and 4 of level 2.
        assert!((level.value - iteration / 2.0).abs() < 1e-12);
        let factor = if iteration > 2.0 { 0.0 } else { 1.0 };
        assert!((single(results, "helper_factor").value - factor).abs() < 1e-12);
        let share = number(&group(results, "policy", None), "helper_share");
        assert_eq!(share.is_some_and(|share| share > 0.0), factor > 0.0);
        // The setting of R1 does not depend on the level.
        assert_eq!(of(results, "no_learning"), of(&newest, "no_learning"));
        let given = level.conditions.as_ref().and_then(|c| c.get("checkpoint"));
        assert_eq!(given, Some(&ConditionValue::Number(iteration)));
        assert_eq!(text(level, "checkpoint_rule"), Some(rule));
        assert!((single(results, "level_passed").value - passed).abs() < 1e-12);
    };
    let warning = "was not passed";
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

// AC: MP-12.2
#[test]
fn no_learning_has_the_best_setting_of_r1_on_the_springs_of_the_run() -> TestResult {
    let repo = Repo::new()?;
    let played = |out: &str| -> ResultOf<Results> {
        succeeded(&repo.eval(out, &[])?);
        repo.results(out)
    };
    let of = |results: &Results, controller| bits(group(results, controller, None));
    let config = "runs/strike/config.toml";
    let before = played("before.json")?;
    // R1 says how strong the lift is, so only the policy gets the weaker one.
    repo.edit(config, "max_up_force = 450.0", "max_up_force = 200.0")?;
    let weaker = played("weaker.json")?;
    assert_ne!(of(&weaker, "policy"), of(&before, "policy"));
    assert_eq!(of(&weaker, "no_learning"), of(&before, "no_learning"));
    // R1 did not vary this spring, so both have that of the run.
    let (stiff, soft) = ("upright_stiffness = 1000.0", "upright_stiffness = 500.0");
    repo.edit(config, stiff, soft)?;
    let softer = played("softer.json")?;
    assert_ne!(of(&softer, "no_learning"), of(&before, "no_learning"));
    Ok(())
}

/// Runs the command with `--record`: it must fail with `words` before the first step and write
/// nothing.
fn assert_refused(repo: &Repo, more: &[&str], words: &[&str]) -> TestResult {
    let args = [&["--record", "runs/new/rec"], more].concat();
    let output = repo.eval("r4.json", &args)?;
    let log = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{log}");
    for word in words {
        assert!(log.contains(word), "no {word:?} in: {log}");
    }
    assert!(!log.contains("playing"), "{log}");
    assert!(!repo.path("runs/new").exists());
    assert!(!repo.path("r4.json").exists());
    Ok(())
}

// AC: MP-12.2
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

    let recording = repo.path("runs/rec/strike-100.episode.msgpack");
    fs::create_dir_all(repo.path("runs/rec"))?;
    fs::write(&recording, b"old")?;
    let output = repo.eval("r4.json", &["--record", "runs/rec"])?;
    assert_eq!(output.status.code(), Some(1));
    let log = stderr(&output);
    assert!(log.contains("strike-100.episode.msgpack"), "{log}");
    assert!(!log.contains("playing"), "{log}");
    assert_eq!(fs::read(&recording)?, b"old");
    assert_eq!(fs::read_dir(repo.path("runs/rec"))?.count(), 1);
    assert!(!repo.path("r4.json").exists());
    Ok(())
}

// AC: MP-12.2
#[test]
fn a_changed_clip_or_body_is_refused() -> TestResult {
    let repo = Repo::new()?;
    let (settings, _) = repo.task()?;
    for (clip, hash) in [
        ("walk.clip.json", &settings.clip_sha256),
        ("guard_punch.clip.json", &settings.punch_sha256),
    ] {
        let file = repo.path(&format!("data/clips/{clip}"));
        let before = fs::read(&file)?;
        // One more line end: the same clip in other bytes.
        fs::write(&file, [before.as_slice(), b"\n"].concat())?;
        assert_refused(&repo, &[], &[clip, hash])?;
        fs::write(&file, before)?;
    }
    let body = repo.path("bodies/human.body.ron");
    let text = fs::read_to_string(&body)?;
    fs::write(&body, text + "// edited\n")?;
    assert_refused(&repo, &[], &["human.body.ron", &settings.body_sha256])
}

// AC: MP-12.2
#[test]
fn a_checkpoint_that_is_not_there_is_refused() -> TestResult {
    let repo = Repo::new()?;
    assert_refused(&repo, &["--checkpoint", "3"], &["iteration 3", "2, 4"])
}

// AC: MP-12.2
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
    assert_refused(&repo, &["--r1", "fell.json"], &words)
}

// AC: MP-12.2
#[test]
fn a_best_setting_of_r1_on_another_body_is_refused() -> TestResult {
    let repo = Repo::new()?;
    // The run has a body of its own, with a heavier pelvis; the scenes of R1 have the other one.
    let other = "bodies/other.body.ron";
    fs::copy(repo.path("bodies/human.body.ron"), repo.path(other))?;
    repo.edit(other, "mass: 7.8,", "mass: 7.9,")?;
    let config = "runs/strike/config.toml";
    repo.edit(config, "bodies/human.body.ron", other)?;
    let hash = sha256_hex(&fs::read(repo.path(other))?);
    let (settings, _) = Repo::new()?.task()?;
    repo.edit(config, &settings.body_sha256, &hash)?;
    let words = ["walk-bumps-1", "bodies/human.body.ron", other];
    assert_refused(&repo, &[], &words)
}

// AC: MP-12.2
#[test]
fn neither_the_number_nor_the_seed_of_the_strikes_is_an_option() -> TestResult {
    let repo = Repo::new()?;
    for option in ["--episodes", "--seed"] {
        let output = repo.eval("r4.json", &[option, "1"])?;
        assert_eq!(output.status.code(), Some(2), "{option}");
        assert!(stderr(&output).contains(option));
    }
    Ok(())
}

// AC: MP-12.2
#[test]
fn recordings_are_removed_when_the_results_cannot_be_written() -> TestResult {
    let repo = Repo::new()?;
    // The file appears while the episodes run, after the check of `--out`.
    let (out, record) = (repo.path("r4.json"), repo.path("runs/new/rec"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_motion"))
        .current_dir(repo.root())
        .args(["eval", "strike", "--run", "runs/strike", "--threads", "1"])
        .args(["--out", "r4.json", "--record", "runs/new/rec"])
        .stderr(Stdio::null())
        .spawn()?;
    while !record.exists() {
        assert!(child.try_wait()?.is_none(), "it ended without a recording");
        std::thread::sleep(Duration::from_millis(1));
    }
    fs::write(&out, b"mine")?;
    assert_eq!(child.wait()?.code(), Some(1));
    assert_eq!(fs::read(&out)?, b"mine");
    assert!(!repo.path("runs/new").exists());
    Ok(())
}
