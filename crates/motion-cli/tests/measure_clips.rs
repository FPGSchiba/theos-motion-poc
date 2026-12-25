//! `motion measure` with clips and without `--episodes`, on the real binary, in a temporary git
//! repository that holds the human body, a synthetic walk and short synthetic scenes. No motion
//! data is needed: every clip is made by the tests of `motion-drive`, and the tests say so.

#![cfg(test)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motion_drive::Stage;
use motion_drive::episode::{self, Setup};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::EpisodeWriter;
use motion_formats::results::{self, Measure, Physics, Results};
use motion_metrics::{Input, StrikeMode, Totals};
use motion_sim::settings::standard;

// The same synthetic clips and scenes as the tests of `motion-drive`.
#[path = "../../motion-drive/tests/drive/sweeps.rs"]
#[expect(dead_code, reason = "this test uses a part of the sweep fixtures")]
mod sweeps;
#[path = "../../motion-drive/tests/drive/synthetic.rs"]
#[expect(dead_code, reason = "this test uses a part of the synthetic stand-ins")]
mod synthetic;

use sweeps::{COMMIT, Files, walking};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Steps of the scenes: enough for the walk to start and a punch-free stretch to be measured.
const STEPS: u32 = 90;

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("git runs");
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// A repository with `walk` (the synthetic walk with its helper) and `bare` (the same without
/// helper), and one commit.
fn repository() -> Files {
    let walk = walking("walk", 1, STEPS);
    let bare = motion_formats::scene::Scene {
        name: "bare".to_owned(),
        helper: None,
        ..walk.clone()
    };
    let files = Files::holding(&[walk, bare]);
    git(files.root(), &["init", "--quiet"]);
    git(files.root(), &["add", "bodies", "scenes"]);
    git(files.root(), &["commit", "--quiet", "-m", "first"]);
    files
}

fn measure(repo: &Files, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_motion"))
        .arg("measure")
        .args(args)
        .current_dir(repo.root())
        .env(
            "GIT_CEILING_DIRECTORIES",
            repo.root().parent().unwrap_or(repo.root()),
        )
        .output()
        .expect("the binary runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn load(path: &Path) -> Results {
    results::load(&fs::read_to_string(path).expect("a file")).expect("a valid results file")
}

/// Every file and folder below `root` except `.git`, relative, sorted.
fn tree(root: &Path) -> BTreeSet<PathBuf> {
    fn walk(root: &Path, dir: &Path, found: &mut BTreeSet<PathBuf>) {
        for entry in fs::read_dir(dir).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            found.insert(path.strip_prefix(root).expect("below").to_path_buf());
            if path.is_dir() {
                walk(root, &path, found);
            }
        }
    }
    let mut found = BTreeSet::new();
    walk(root, root, &mut found);
    found
}

fn value(results: &Results, scene: &str, name: &str) -> Option<f64> {
    let wanted = ConditionValue::Text(scene.to_owned());
    let of_scene =
        |m: &&Measure| m.conditions.as_ref().and_then(|c| c.get("scene")) == Some(&wanted);
    results
        .values
        .iter()
        .filter(of_scene)
        .find(|m| m.name == name)
        .map(|m| m.value)
}

/// The scene `walk` run in this process, as `motion measure` would run it.
fn simulated(repo: &Files, name: &str) -> episode::Played {
    let file = repo.root().join(sweeps::scene_file(name));
    let stage = Stage::load(&file, repo.root(), &repo.data()).expect("a stage");
    let settings = standard();
    let setup = Setup {
        settings: &settings,
        commit: COMMIT,
        conditions: None,
    };
    episode::run(&stage, &setup, None).expect("the scene runs")
}

/// Writes the episode of `played` to `folder/<name>.episode.msgpack`.
fn record(folder: &Path, name: &str, played: &episode::Played) {
    fs::create_dir_all(folder).expect("a folder");
    let episode = &played.episode;
    let mut writer = EpisodeWriter::new(Vec::new(), episode.header()).expect("a valid header");
    for step in episode.steps() {
        writer.step(step).expect("a valid step");
    }
    let bytes = writer
        .finish(episode.end().reason)
        .expect("a vector takes it");
    fs::write(folder.join(format!("{name}.episode.msgpack")), bytes).expect("a file");
}

#[test]
fn a_recorded_episode_of_a_scene_with_clips_gets_the_values_against_its_clips() -> TestResult {
    let repo = repository();
    let played = simulated(&repo, "walk");
    record(&repo.root().join("eps"), "walk", &played);
    let reference = played
        .reference
        .as_ref()
        .expect("a scene with clips has one");
    let input = Input {
        episode: &played.episode,
        strikes: StrikeMode::Skip,
        reference: Some(reference),
    };
    let expected = Totals::of(&input)?.measures(&Conditions::default())?;
    let expected = |name: &str| expected.iter().find(|m| m.name == name).map(|m| m.value);

    // `--data` is left out: its default is `data`, below the folder the command runs in.
    let output = measure(
        &repo,
        &[
            "scenes/walk.scene.ron",
            "--episodes",
            "eps",
            "--out",
            "out.json",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let found = load(&repo.root().join("out.json"));
    let joint_error = value(&found, "walk", "joint_error").expect("joint_error is written");
    let drift = value(&found, "walk", "pelvis_drift").expect("pelvis_drift is written");
    assert!(joint_error > 0.0, "{joint_error}");
    assert!((joint_error - expected("joint_error").expect("computed")).abs() < 1e-9);
    assert!((drift - expected("pelvis_drift").expect("computed")).abs() < 1e-9);
    assert!(
        !stderr(&output).contains("not read yet"),
        "{}",
        stderr(&output)
    );
    Ok(())
}

#[test]
fn a_clip_with_another_hash_is_refused_and_nothing_is_written() {
    let repo = repository();
    record(&repo.root().join("eps"), "walk", &simulated(&repo, "walk"));
    // The punch where the walk was: a valid clip, but not the one of the episode.
    let other = repo.root().join("other data");
    let punch = fs::read_to_string(repo.data().join(sweeps::PUNCH_FILE)).expect("the punch");
    let target = other.join(synthetic::WALK_FILE);
    fs::create_dir_all(target.parent().expect("a folder")).expect("a folder");
    fs::write(&target, punch).expect("a file");
    let before = tree(repo.root());
    let output = measure(
        &repo,
        &[
            "scenes/walk.scene.ron",
            "--episodes",
            "eps",
            "--data",
            "other data",
            "--out",
            "out.json",
        ],
    );
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(
        text.contains("sha256") && text.contains("walk.episode.msgpack"),
        "{text}"
    );
    assert_eq!(tree(repo.root()), before);
}

#[test]
fn a_missing_clip_file_says_to_fetch_the_clips() {
    let repo = repository();
    record(&repo.root().join("eps"), "walk", &simulated(&repo, "walk"));
    let before = tree(repo.root());
    for args in [
        &["scenes/walk.scene.ron", "--episodes", "eps"][..],
        &["scenes/walk.scene.ron"][..],
    ] {
        let mut all = args.to_vec();
        all.extend(["--data", "nothing here", "--out", "out.json"]);
        let output = measure(&repo, &all);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert!(
            stderr(&output).contains("motion fetch-clips"),
            "{}",
            stderr(&output)
        );
        assert_eq!(tree(repo.root()), before);
    }
}

#[test]
fn without_episodes_each_scene_is_simulated_with_its_own_helper_twice_alike() {
    let repo = repository();
    let scenes = ["scenes/walk.scene.ron", "scenes/bare.scene.ron"];
    for out in ["one.json", "two.json"] {
        let mut args = scenes.to_vec();
        args.extend(["--out", out]);
        let output = measure(&repo, &args);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    }
    let (one, two) = (
        load(&repo.root().join("one.json")),
        load(&repo.root().join("two.json")),
    );
    assert_eq!(one.values, two.values);
    assert_eq!(one.physics, Physics::Rapier(standard()));
    assert_eq!(one.commit, git(repo.root(), &["rev-parse", "HEAD"]));
    assert_eq!(one.seeds, [1]);
    assert!(one.command.starts_with("motion measure"), "{}", one.command);

    // The helper of `walk` lifts and that of `bare` does not exist.
    let share = |scene| value(&one, scene, "helper_share").expect("helper_share is written");
    assert!(share("walk") > 0.0, "{}", share("walk"));
    assert!(share("bare").abs() < 1e-12, "{}", share("bare"));
    // Both scenes have the clips, so both have a joint error.
    for scene in ["walk", "bare"] {
        assert!(value(&one, scene, "joint_error").is_some(), "{scene}");
    }
    // The values are those of the same scene run in this process.
    let played = simulated(&repo, "walk");
    let input = Input {
        episode: &played.episode,
        strikes: StrikeMode::Search,
        reference: played.reference.as_ref(),
    };
    let expected = Totals::of(&input).expect("measured");
    let measures = expected.measures(&Conditions::default()).expect("values");
    let joint = measures
        .iter()
        .find(|m| m.name == "joint_error")
        .expect("a value");
    let found = value(&one, "walk", "joint_error").expect("written");
    assert!(
        (found - joint.value).abs() < 1e-9,
        "{found} vs {}",
        joint.value
    );
}

#[test]
fn the_help_says_what_happens_without_episodes() {
    let output = Command::new(env!("CARGO_BIN_EXE_motion"))
        .args(["measure", "--help"])
        .output()
        .expect("the binary runs");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    for word in ["simulated", "standard", "root of the repository", "--data"] {
        assert!(text.contains(word), "`{word}` is not in: {text}");
    }
}

/// Writes the scene of `scenes/walk.scene.ron` under the name `name` into `file`.
fn renamed(repo: &Files, file: &str, name: &str) {
    let text = fs::read_to_string(repo.root().join("scenes/walk.scene.ron")).expect("a scene");
    let renamed = text.replacen("\"walk\"", &format!("{name:?}"), 1);
    assert_ne!(text, renamed, "the scene file has no name `walk`");
    repo.write(file, &renamed);
}

#[test]
fn a_scene_name_that_is_no_file_name_is_refused_before_anything_runs_or_is_written() {
    let repo = repository();
    renamed(&repo, "more/escaped.scene.ron", "../escaped");
    renamed(&repo, "more/slash.scene.ron", "walk/punch");
    renamed(&repo, "more/upper.scene.ron", "Walk");
    let before = tree(repo.root());
    for (file, named) in [
        ("more/escaped.scene.ron", "../escaped"),
        ("more/slash.scene.ron", "walk/punch"),
        ("more/upper.scene.ron", "Walk"),
    ] {
        let output = measure(
            &repo,
            &[
                "scenes/walk.scene.ron",
                file,
                "--out",
                "o.json",
                "--strikes",
                "e/rep",
            ],
        );
        let message = stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{message}");
        assert!(
            message.contains(named) && message.contains(file),
            "{message}"
        );
        assert!(!message.contains("panicked"), "{message}");
        assert_eq!(tree(repo.root()), before, "{named}");
    }
}

#[test]
fn out_and_strikes_are_compared_as_absolute_paths() {
    let repo = repository();
    // `--out` is below `--strikes`, written in two ways: the folder is the one that is created,
    // not a missing one.
    let output = measure(
        &repo,
        &[
            "scenes/walk.scene.ron",
            "--strikes",
            "rv",
            "--out",
            "./rv/o.json",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(repo.root().join("rv/o.json").exists());
}

#[test]
fn an_out_in_the_place_of_the_strikes_folder_is_refused_before_a_scene_is_read() {
    let repo = repository();
    for strikes in ["x", "x/sub", "x/sub/deeper"] {
        // No such scene: the paths are refused before anybody looks for it.
        let args = ["none.scene.ron", "--out", "x", "--strikes", strikes];
        let output = measure(&repo, &args);
        let message = stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{message}");
        assert!(
            message.contains("--out (") && message.contains("--strikes ("),
            "{message}"
        );
        assert!(!repo.root().join("x").exists());
    }
}
