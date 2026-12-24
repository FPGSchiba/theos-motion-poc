//! `motion measure` on the real binary, with synthetic scenes and episodes in temporary folders.

#![cfg(test)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motion_formats::results::{self, Physics, Results};
use motion_formats::strike;

#[path = "measure/synthetic.rs"]
mod synthetic;

use synthetic::{Folder, chest_strikes, header, physics};

/// Runs `motion` with `args` in the folder of this crate, which is a git checkout: the command
/// takes the commit of its working folder.
fn motion(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_motion"))
        .arg("measure")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("the binary runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Two scenes, `flat` with a helper that lifts 250 N and `walk` with 100 N (of a weight of 500 N),
/// and an episode of each in the folder `inputs`.
fn inputs() -> (Folder, [PathBuf; 2]) {
    let inputs = Folder::new();
    let scenes = ["flat", "walk"].map(|name| inputs.scene(&header(name, 0)));
    inputs.episode("a", &header("flat", 1), 250.0);
    inputs.episode("b", &header("walk", 7), 100.0);
    (inputs, scenes)
}

/// Every file and folder below `root` with its content, to see that nothing changed.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    let mut open = vec![root.to_path_buf()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(&folder).expect("a readable folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                found.insert(path.clone(), None);
                open.push(path);
            } else {
                let content = fs::read(&path).expect("a readable file");
                found.insert(path, Some(content));
            }
        }
    }
    found
}

fn load(path: &Path) -> Results {
    let text = fs::read_to_string(path).expect("the results file is there");
    results::load(&text).expect("a valid results file")
}

fn value(results: &Results, scene: &str, name: &str) -> Option<f64> {
    let of_scene = |m: &&motion_formats::results::Measure| {
        let scene_of = m.conditions.as_ref().and_then(|c| c.get("scene"));
        scene_of
            == Some(&motion_formats::conditions::ConditionValue::Text(
                scene.to_owned(),
            ))
    };
    results
        .values
        .iter()
        .filter(of_scene)
        .find(|m| m.name == name)
        .map(|m| m.value)
}

// AC: MP-07.4
#[test]
fn a_run_over_two_scenes_writes_a_valid_results_file() {
    let (inputs, [flat, walk]) = inputs();
    let outputs = Folder::new();
    let out = outputs.path().join("measure.json");
    let output = motion(&[
        &flat,
        &walk,
        "--episodes".as_ref(),
        inputs.path(),
        "--out".as_ref(),
        &out,
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    let results = load(&out);
    assert!((value(&results, "flat", "helper_share").expect("written") - 50.0).abs() < 1e-6);
    assert!((value(&results, "walk", "helper_share").expect("written") - 20.0).abs() < 1e-6);
    assert_eq!(results.seeds, [1, 7]);
    assert_eq!(results.physics, Physics::Rapier(physics()));
    assert_eq!(results.question, None);
    assert!(
        results.command.starts_with("motion measure "),
        "{}",
        results.command
    );
    // A path with a space is quoted.
    let quoted = format!("\"{}\"", inputs.path().display());
    assert!(results.command.contains(&quoted), "{}", results.command);
    assert!(results.command.contains("--out"), "{}", results.command);
}

// AC: MP-07.4
#[test]
fn strikes_writes_the_reports_and_creates_the_folder() {
    let (inputs, scenes) = inputs();
    let outputs = Folder::new();
    let out = outputs.path().join("measure.json");
    let reports = outputs.path().join("below").join("reports");
    let args = [
        scenes[0].as_path(),
        scenes[1].as_path(),
        "--episodes".as_ref(),
        inputs.path(),
        "--out".as_ref(),
        &out,
        "--strikes".as_ref(),
        &reports,
    ];
    let output = motion(&args);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    for (name, episode) in [("a", "a.episode.msgpack"), ("b", "b.episode.msgpack")] {
        let text = fs::read_to_string(reports.join(format!("{name}.strikes.json")))
            .expect("a report per episode");
        let report = strike::load(&text).expect("a valid report");
        assert_eq!(report.episode, episode);
    }
    load(&out);
}

// AC: MP-07.4
#[test]
fn notes_are_on_stderr() {
    let (inputs, scenes) = inputs();
    // An episode of a scene that is not in the list, and a body whose striker has no limb.
    inputs.episode("c", &header("other", 1), 0.0);
    inputs.episode("d", &chest_strikes(header("chesty", 2)), 0.0);
    let chesty = inputs.scene(&header("chesty", 0));
    let outputs = Folder::new();
    let out = outputs.path().join("measure.json");
    let args = [
        scenes[0].as_path(),
        chesty.as_path(),
        "--episodes".as_ref(),
        inputs.path(),
        "--out".as_ref(),
        &out,
    ];
    let output = motion(&args);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(text.contains("c.episode.msgpack"), "{text}");
    assert!(text.contains("is left out"), "{text}");
    assert!(text.contains("have no strike values"), "{text}");
    assert!(String::from_utf8_lossy(&output.stdout).is_empty());
}

/// Checks that `output` is a failure that names `word`, and that nothing under `roots` changed
/// against `before`.
fn refused(
    output: &Output,
    word: &str,
    roots: &[&Path],
    before: &[BTreeMap<PathBuf, Option<Vec<u8>>>],
) {
    assert_eq!(output.status.code(), Some(1), "{}", stderr(output));
    let text = stderr(output);
    assert!(
        text.starts_with("error: ") || text.contains("\nerror: "),
        "{text}"
    );
    assert!(text.contains(word), "`{word}` is not in: {text}");
    for (root, snapshot_before) in roots.iter().zip(before) {
        assert_eq!(
            &snapshot(root),
            snapshot_before,
            "{} changed",
            root.display()
        );
    }
}

// AC: MP-07.4
#[test]
fn an_error_of_the_measurement_writes_nothing() {
    let (inputs, [flat, _]) = inputs();
    let outputs = Folder::new();
    let missing = inputs.scene(&header("lost", 0));
    let out = outputs.path().join("measure.json");
    let reports = outputs.path().join("reports");
    let before = [snapshot(inputs.path()), snapshot(outputs.path())];
    let args = [
        flat.as_path(),
        missing.as_path(),
        "--episodes".as_ref(),
        inputs.path(),
        "--out".as_ref(),
        &out,
        "--strikes".as_ref(),
        &reports,
    ];
    let output = motion(&args);
    // The new scene file is in `inputs`, so take its snapshot afterwards for the check.
    let before = [snapshot(inputs.path()), before[1].clone()];
    refused(&output, "`lost`", &[inputs.path(), outputs.path()], &before);
}

// AC: MP-07.4
#[test]
fn an_existing_out_file_is_kept() {
    let (inputs, [flat, walk]) = inputs();
    let outputs = Folder::new();
    let out = outputs.write("measure.json", "keep me");
    let before = [snapshot(inputs.path()), snapshot(outputs.path())];
    let args = [
        flat.as_path(),
        walk.as_path(),
        "--episodes".as_ref(),
        inputs.path(),
        "--out".as_ref(),
        &out,
    ];
    let output = motion(&args);
    refused(
        &output,
        "measure.json",
        &[inputs.path(), outputs.path()],
        &before,
    );
}

// AC: MP-07.4
#[test]
fn an_existing_report_is_kept_and_no_new_file_stays() {
    let (inputs, [flat, walk]) = inputs();
    let outputs = Folder::new();
    // `a` is written before `b` would be: it must not stay.
    outputs.write("reports/b.strikes.json", "keep me");
    let out = outputs.path().join("measure.json");
    let reports = outputs.path().join("reports");
    let before = [snapshot(inputs.path()), snapshot(outputs.path())];
    let args = [
        flat.as_path(),
        walk.as_path(),
        "--episodes".as_ref(),
        inputs.path(),
        "--out".as_ref(),
        &out,
        "--strikes".as_ref(),
        &reports,
    ];
    let output = motion(&args);
    refused(
        &output,
        "b.strikes.json",
        &[inputs.path(), outputs.path()],
        &before,
    );
}

// AC: MP-07.4
#[test]
fn an_out_file_in_a_missing_folder_leaves_no_report_and_no_folder() {
    let (inputs, [flat, walk]) = inputs();
    let outputs = Folder::new();
    let out = outputs.path().join("missing").join("measure.json");
    let reports = outputs.path().join("reports");
    let before = [snapshot(inputs.path()), snapshot(outputs.path())];
    let args = [
        flat.as_path(),
        walk.as_path(),
        "--episodes".as_ref(),
        inputs.path(),
        "--out".as_ref(),
        &out,
        "--strikes".as_ref(),
        &reports,
    ];
    let output = motion(&args);
    refused(
        &output,
        "measure.json",
        &[inputs.path(), outputs.path()],
        &before,
    );
}

// AC: MP-07.4
#[test]
fn without_episodes_it_is_a_usage_error() {
    let (inputs, [flat, _]) = inputs();
    let outputs = Folder::new();
    let out = outputs.path().join("measure.json");
    let before = snapshot(outputs.path());
    let output = motion(&[&flat, "--out".as_ref(), &out]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("--episodes"),
        "{}",
        stderr(&output)
    );
    assert_eq!(snapshot(outputs.path()), before);
    drop(inputs);
}
