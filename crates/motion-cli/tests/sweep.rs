//! `motion sweep` on the real binary, in a temporary git repository with a space in its path that
//! holds the human body, synthetic clips and short synthetic scenes. No motion data is needed.

#![cfg(test)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motion_formats::conditions::ConditionValue;
use motion_formats::episode::EpisodeReader;
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Physics, Question, Results};
use motion_formats::strike;
use motion_sim::settings::standard;

// The same synthetic clips and scenes as the tests of `motion-drive`.
#[path = "../../motion-drive/tests/drive/sweeps.rs"]
#[expect(dead_code, reason = "this test uses a part of the sweep fixtures")]
mod sweeps;
#[path = "../../motion-drive/tests/drive/synthetic.rs"]
#[expect(dead_code, reason = "this test uses a part of the synthetic stand-ins")]
mod synthetic;

use sweeps::Files;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PLAN: &str = r#"(
    version: 1,
    grid_scenes: ["scenes/flat.scene.ron", "scenes/bumps.scene.ron"],
    other_scenes: ["scenes/shoves.scene.ron"],
    punch: (scene: "scenes/punch.scene.ron", part: "right_hand", first_start: 60, starts: 3),
    grid: (
        hip_height: [0.95],
        stiffness: [10000.0],
        damping_per_stiffness: 0.1,
        max_up_force: [0.0, 700.0],
        max_side_force: [400.0],
        max_upright_torque: [400.0],
    ),
)"#;

/// The names of the three strike reports of `PLAN`.
const REPORTS: [&str; 3] = [
    "punch-060.strikes.json",
    "punch-061.strikes.json",
    "punch-062.strikes.json",
];
const RECORDINGS: [&str; 4] = [
    "flat.episode.msgpack",
    "bumps.episode.msgpack",
    "shoves.episode.msgpack",
    "punch.episode.msgpack",
];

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

/// A repository with the files of a small sweep and one commit.
fn repository() -> Files {
    let files = Files::holding(&sweeps::scenes());
    files.write("scenes/small.sweep.ron", PLAN);
    git(files.root(), &["init", "--quiet"]);
    git(files.root(), &["add", "bodies", "scenes"]);
    git(files.root(), &["commit", "--quiet", "-m", "first"]);
    files
}

fn sweep(repo: &Files, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_motion"))
        .arg("sweep")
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

fn number(conditions: Option<&motion_formats::conditions::Conditions>, key: &str) -> Option<f64> {
    match conditions?.get(key)? {
        ConditionValue::Number(n) => Some(*n),
        ConditionValue::Text(_) => None,
    }
}

const BASE: [&str; 4] = ["--plan", "scenes/small.sweep.ron", "--out", "r1.json"];

/// The arguments of a sweep that writes `out` and what `option` stands for to `folder`.
fn with_folder<'a>(out: &'a str, option: &'a str, folder: &'a str) -> [&'a str; 6] {
    let plan = "scenes/small.sweep.ron";
    ["--plan", plan, "--out", out, option, folder]
}

// AC: MP-08.4
#[test]
fn sweep_writes_a_results_file_recordings_and_reports() -> TestResult {
    let repo = repository();
    let mut args = BASE.to_vec();
    args.extend(["--recordings", "runs/rec", "--strikes", "runs/strikes"]);
    let output = sweep(&repo, &args);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    let found = load(&repo.root().join("r1.json"));
    assert_eq!(found.question, Some(Question::R1));
    assert!(
        found.command.starts_with("motion sweep"),
        "{}",
        found.command
    );
    assert!(
        found.command.contains("scenes/small.sweep.ron"),
        "{}",
        found.command
    );
    assert_eq!(found.commit, git(repo.root(), &["rev-parse", "HEAD"]));
    assert_eq!(found.physics, Physics::Rapier(standard()));
    // The two settings of the grid are in the values.
    let lifts: BTreeSet<u64> = found
        .values
        .iter()
        .filter(|v| v.name == "helper_share")
        .filter_map(|v| number(v.conditions.as_ref(), "max_up_force"))
        .map(f64::to_bits)
        .collect();
    assert!(lifts.contains(&0.0_f64.to_bits()) && lifts.contains(&700.0_f64.to_bits()));
    assert!(found.values.iter().any(|v| v.name == "usable_settings"));

    for name in REPORTS {
        let text = fs::read_to_string(repo.root().join("runs/strikes").join(name))?;
        strike::load(&text)?;
    }
    for name in RECORDINGS {
        let file = fs::File::open(repo.root().join("runs/rec").join(name))?;
        let reader = EpisodeReader::new(std::io::BufReader::new(file))?;
        assert_eq!(
            format!("{}.episode.msgpack", reader.header().scene.name),
            name
        );
    }
    Ok(())
}

// AC: MP-08.4
#[test]
fn without_recordings_and_strikes_only_the_results_file_is_written() {
    let repo = repository();
    let before = tree(repo.root());
    let output = sweep(&repo, &BASE);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let after = tree(repo.root());
    let new: Vec<_> = after.difference(&before).collect();
    assert_eq!(new, [&PathBuf::from("r1.json")]);
}

#[test]
fn the_iterations_of_the_solver_are_in_the_physics_of_the_file() {
    let repo = repository();
    let mut args = BASE.to_vec();
    args.extend(["--internal-pgs-iterations", "4"]);
    let output = sweep(&repo, &args);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let want = PhysicsSettings {
        internal_pgs_iterations: 4,
        ..standard()
    };
    assert_ne!(want, standard());
    assert_eq!(
        load(&repo.root().join("r1.json")).physics,
        Physics::Rapier(want)
    );
}

#[test]
fn zero_iterations_are_a_usage_error() {
    let repo = repository();
    let mut args = BASE.to_vec();
    args.extend(["--internal-pgs-iterations", "0"]);
    let output = sweep(&repo, &args);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(!repo.root().join("r1.json").exists());
}

/// Runs `args` that the command must refuse, and checks that it names `named`, exits with 1 and
/// leaves every file as it was.
fn refused(repo: &Files, args: &[&str], named: &str) {
    let before: Vec<(PathBuf, Option<Vec<u8>>)> = tree(repo.root())
        .into_iter()
        .map(|p| {
            let content = fs::read(repo.root().join(&p)).ok();
            (p, content)
        })
        .collect();
    let output = sweep(repo, args);
    let message = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{args:?}: {message}");
    assert!(message.contains(named), "{args:?}: {message}");
    assert!(!message.contains("panicked"), "{message}");
    let after: Vec<(PathBuf, Option<Vec<u8>>)> = tree(repo.root())
        .into_iter()
        .map(|p| {
            let content = fs::read(repo.root().join(&p)).ok();
            (p, content)
        })
        .collect();
    assert_eq!(before, after, "{args:?}");
}

#[test]
fn an_existing_out_is_refused() {
    let repo = repository();
    repo.write("r1.json", "keep me");
    refused(&repo, &BASE, "r1.json");
}

#[test]
fn an_existing_recording_is_refused_and_named() {
    let repo = repository();
    repo.write("runs/rec/punch.episode.msgpack", "keep me");
    let mut args = BASE.to_vec();
    args.extend(["--recordings", "runs/rec"]);
    refused(&repo, &args, "punch.episode.msgpack");
}

#[test]
fn an_existing_report_is_refused_and_named() {
    let repo = repository();
    repo.write("runs/strikes/punch-061.strikes.json", "keep me");
    let mut args = BASE.to_vec();
    args.extend(["--strikes", "runs/strikes"]);
    refused(&repo, &args, "punch-061.strikes.json");
}

#[test]
fn an_out_that_is_also_a_recording_or_a_report_is_refused() {
    let repo = repository();
    for (option, out, folder) in [
        ("--recordings", "rec/flat.episode.msgpack", "rec"),
        ("--strikes", "strikes/punch-060.strikes.json", "strikes"),
    ] {
        let args = with_folder(out, option, folder);
        refused(&repo, &args, "is also a re");
    }
}

#[test]
fn an_out_in_the_place_of_a_folder_the_command_creates_is_refused_before_the_run() {
    let repo = repository();
    for option in ["--recordings", "--strikes"] {
        for folder in ["runs", "runs/sub", "runs/sub/deeper"] {
            let args = with_folder("runs", option, folder);
            refused(&repo, &args, &format!("{option} ("));
        }
    }
}

#[test]
fn a_missing_clip_says_to_fetch_the_clips() {
    let repo = repository();
    fs::remove_file(repo.data().join("clips/punch.clip.json")).expect("a clip");
    refused(&repo, &BASE, "motion fetch-clips");
}

#[test]
fn a_plan_with_an_unknown_key_is_refused() {
    let repo = repository();
    repo.write(
        "scenes/bad.sweep.ron",
        &PLAN.replace("version: 1,", "version: 1, speed: 3,"),
    );
    refused(
        &repo,
        &["--plan", "scenes/bad.sweep.ron", "--out", "r1.json"],
        "speed",
    );
}

#[test]
fn an_out_deeper_than_a_folder_the_command_creates_is_refused_before_the_run() {
    let repo = repository();
    // Only `runs/rec` and `runs/strikes` are made, never `sub` below them.
    for (option, folder) in [("--recordings", "runs/rec"), ("--strikes", "runs/strikes")] {
        let out = format!("{folder}/sub/r1.json");
        refused(&repo, &with_folder(&out, option, folder), "does not exist");
    }
    assert!(!repo.root().join("runs").exists());
}

#[test]
fn an_out_in_a_folder_the_command_creates_is_accepted() {
    let repo = repository();
    let args = with_folder("runs/rec/r1.json", "--recordings", "runs/rec");
    let output = sweep(&repo, &args);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(repo.root().join("runs/rec/r1.json").exists());
}

#[test]
fn a_recordings_or_strikes_folder_that_is_a_file_or_below_one_is_refused_before_the_run() {
    let repo = repository();
    repo.write("runs/blocked", "a file");
    for option in ["--recordings", "--strikes"] {
        for folder in ["runs/blocked", "runs/blocked/sub"] {
            let mut args = BASE.to_vec();
            args.extend([option, folder]);
            refused(&repo, &args, "is a file");
        }
    }
}

#[test]
fn an_out_written_differently_from_a_recording_is_refused_before_the_run() {
    let repo = repository();
    fs::create_dir_all(repo.root().join("runs/rec")).expect("a folder");
    let out = "./runs/rec/flat.episode.msgpack";
    let args = with_folder(out, "--recordings", "runs/rec");
    refused(&repo, &args, "is also a recording");
}
