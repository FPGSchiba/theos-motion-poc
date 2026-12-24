//! Tests of measuring files, the good path (task 7); the errors are in `measure_errors`. Every
//! scene and episode is synthetic: the walker of 500 N, standing at 60 steps per second, with a
//! helper of a known force.

use std::path::PathBuf;

use motion_formats::body::Role;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{ClipHash, EndReason, Header, Step};
use motion_formats::results::{self, Machine, Measure, Physics, Results};
use motion_formats::scene::{HelperSettings, SceneClip};
use motion_formats::{FormatName, FormatVersion, strike};
use motion_metrics::measure::{Measurement, Note, Request, run};
use motion_metrics::{DETECTION, Episode};

use crate::support::{Folder, bytes, episode_with, fall_in_step, header, index};

pub fn numbers(list: &[(&str, f64)]) -> Conditions {
    let pairs = list
        .iter()
        .map(|(name, n)| ((*name).to_owned(), ConditionValue::Number(*n)));
    Conditions::new(pairs.collect())
}

/// The header of an episode of the scene `scene` with `seed`.
pub fn header_of(scene: &str, seed: u64) -> Header {
    let mut header = header();
    scene.clone_into(&mut header.scene.name);
    header.scene.seed = seed;
    header
}

pub fn with_conditions(header: Header, conditions: Conditions) -> Header {
    Header {
        conditions: Some(conditions),
        ..header
    }
}

/// An episode of `count` steps in which the helper lifts with `force` newtons.
fn lifted(header: Header, count: u32, force: f32) -> Episode {
    episode_with(header, count, EndReason::Finished, |_, step| {
        step.helper.force = [0.0, force, 0.0];
    })
}

pub fn still(header: Header) -> Episode {
    lifted(header, 30, 0.0)
}

/// A change that lets the hand strike with 5 m/s in step 20.
fn punch(n: u32, step: &mut Step) {
    if n == 20 {
        step.parts[index("hand")].velocity = [5.0, 0.0, 0.0];
    }
}

fn measure(folder: &Folder, scenes: &[PathBuf], reports: bool) -> Measurement {
    let request = Request {
        scenes,
        episodes: folder.path(),
        commit: &header().commit,
        reports,
    };
    run(&request).expect("the episodes can be measured")
}

fn text(value: &str) -> ConditionValue {
    ConditionValue::Text(value.to_owned())
}

fn condition<'a>(measure: &'a Measure, name: &str) -> Option<&'a ConditionValue> {
    measure.conditions.as_ref().and_then(|c| c.get(name))
}

/// The conditions of every point, in the order of the values.
fn points(measurement: &Measurement) -> Vec<Conditions> {
    measurement
        .values
        .iter()
        .filter(|m| m.name == "episodes")
        .map(|m| m.conditions.clone().expect("a scene at least"))
        .collect()
}

/// The value `name` of the point at `place` of [`points`].
fn value_of(measurement: &Measurement, place: usize, name: &str) -> Option<f64> {
    let point = &points(measurement)[place];
    let belongs = |m: &&Measure| {
        m.name == name
            && point
                .iter()
                .all(|(key, value)| condition(m, key) == Some(value))
    };
    measurement
        .values
        .iter()
        .find(belongs)
        .map(|measure| measure.value)
}

fn near(value: Option<f64>, expected: f64) {
    let value = value.expect("the value is written");
    assert!((value - expected).abs() < 1e-6, "{value} vs {expected}");
}

/// The conditions `given`, and those every value of the scene `scene` has.
fn full(scene: &str, given: &[(&str, f64)]) -> Conditions {
    let own = [
        ("scene".to_owned(), text(scene)),
        ("controller".to_owned(), text("synthetic")),
    ];
    let given = numbers(given);
    let given = given.iter().map(|(name, v)| (name.clone(), v.clone()));
    Conditions::new(given.chain(own).collect())
}

/// Two scenes, one as a file and one in a folder, and four episodes: `a` to `d`.
fn sweep(folder: &Folder) -> [PathBuf; 2] {
    let flat = folder.scene("flat.ron", &header_of("flat", 0).scene);
    let walk = folder.scene("more scenes/walk.scene.ron", &header_of("walk", 0).scene);
    folder.write("more scenes/notes.txt", "no scene");
    let force =
        |seed, force| with_conditions(header_of("flat", seed), numbers(&[("max_up_force", force)]));
    folder.episode("a", &lifted(header_of("walk", 7), 30, 100.0));
    folder.episode("b", &lifted(force(2, 300.0), 60, 250.0));
    let fallen = episode_with(
        force(1, 0.0),
        120,
        EndReason::Finished,
        fall_in_step("pelvis", 60),
    );
    folder.episode("c", &fallen);
    folder.episode("d", &lifted(force(1, 300.0), 180, 50.0));
    [flat, walk.parent().expect("its folder").to_path_buf()]
}

// AC: MP-07.4
#[test]
fn episodes_become_points_with_known_values() {
    let folder = Folder::new();
    let scenes = sweep(&folder);
    let measurement = measure(&folder, &scenes, false);
    // In the order of the scenes, then of the files.
    assert_eq!(
        points(&measurement),
        [
            full("flat", &[("max_up_force", 300.0)]),
            full("flat", &[("max_up_force", 0.0)]),
            full("walk", &[]),
        ]
    );
    let value = |place, name| value_of(&measurement, place, name);
    // 60 steps at 250 of 500 N and 180 steps at 50 N: (60·50 + 180·10) / 240 = 20 %.
    assert_eq!(value(0, "episodes"), Some(2.0));
    near(value(0, "helper_share"), 20.0);
    near(value(0, "measured_time"), 4.0);
    assert_eq!(value(0, "falls"), Some(0.0));
    // A fall after 1 s.
    assert_eq!(value(1, "episodes"), Some(1.0));
    near(value(1, "helper_share"), 0.0);
    near(value(1, "measured_time"), 1.0);
    near(value(1, "falls_per_minute"), 60.0);
    // 100 of 500 N for 30 steps.
    near(value(2, "helper_share"), 20.0);
    near(value(2, "measured_time"), 0.5);

    assert_eq!(measurement.seeds, [1, 2, 7]);
    assert_eq!(measurement.physics, header().physics);
    assert!(measurement.notes.is_empty(), "{:?}", measurement.notes);
    assert_eq!(measurement.reports, []);
}

// AC: MP-07.4
#[test]
fn the_values_make_a_valid_results_file() {
    let folder = Folder::new();
    let scenes = sweep(&folder);
    let measurement = measure(&folder, &scenes, false);
    let results = Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question: None,
        command: "synthetic".to_owned(),
        commit: header().commit,
        dirty: false,
        machine: Machine {
            os: "none".to_owned(),
            arch: "none".to_owned(),
            cpu: "none".to_owned(),
            cores: 1,
        },
        physics: Physics::Rapier(measurement.physics),
        seeds: measurement.seeds,
        values: measurement.values,
    };
    results::validate(&results).expect("valid results");
}

// AC: MP-07.4
#[test]
fn a_folder_stands_for_its_scene_files_in_the_order_of_their_names() {
    let folder = Folder::new();
    for (file, scene) in [("2", "first"), ("10", "second"), ("3", "third")] {
        folder.scene(
            &format!("scenes/{file}.scene.ron"),
            &header_of(scene, 0).scene,
        );
        folder.episode(scene, &still(header_of(scene, 0)));
    }
    // Not a scene file of the folder: another ending, a folder below, and a folder that is named
    // like a scene.
    folder.write("scenes/x.SCENE.RON", "no scene");
    folder.write("scenes/x.scene.ron.bak", "no scene");
    folder.write("scenes/below/x.scene.ron", "no scene");
    folder.write("scenes/folder.scene.ron/x", "no scene");
    let measurement = measure(&folder, &[folder.path().join("scenes")], false);
    // "10" comes before "2" as a text.
    let expected = ["second", "first", "third"].map(|scene| full(scene, &[]));
    assert_eq!(points(&measurement), expected);
}

// AC: MP-07.4
#[test]
fn only_episode_files_of_the_folder_itself_are_read() {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    folder.episode("a", &still(header()));
    folder.write("b.episode.msgpack.part", "no episode");
    folder.write("b.msgpack", "no episode");
    folder.write("below/b.episode.msgpack", "no episode");
    folder.write("folder.episode.msgpack/x", "no episode");
    let measurement = measure(&folder, &[scene], false);
    assert_eq!(value_of(&measurement, 0, "episodes"), Some(1.0));
}

// AC: MP-07.4
#[test]
fn missing_and_empty_conditions_are_one_point() {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    folder.episode("a", &still(header_of("flat", 1)));
    let empty = with_conditions(header_of("flat", 2), Conditions::default());
    folder.episode("b", &still(empty));
    let measurement = measure(&folder, &[scene], false);
    assert_eq!(points(&measurement), [full("flat", &[])]);
    assert_eq!(value_of(&measurement, 0, "episodes"), Some(2.0));
}

// AC: MP-07.4
#[test]
fn an_episode_may_have_another_seed_and_helper_than_its_scene_file() {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    let mut header = header_of("flat", 9);
    header.scene.helper = Some(helper(300.0));
    // An empty list says the same as none.
    header.scene.shoves = Some(Vec::new());
    folder.episode("a", &still(header));
    let measurement = measure(&folder, &[scene], false);
    assert_eq!(value_of(&measurement, 0, "episodes"), Some(1.0));
    assert_eq!(measurement.seeds, [9]);
}

/// The settings of a helper that lifts with at most `max_up_force` newtons.
pub fn helper(max_up_force: f32) -> HelperSettings {
    HelperSettings {
        hip_height: 1.0,
        stiffness: 100.0,
        damping: 10.0,
        upright_stiffness: 100.0,
        upright_damping: 10.0,
        max_up_force,
        max_side_force: 100.0,
        max_upright_torque: 100.0,
    }
}

// AC: MP-07.4
#[test]
fn an_episode_of_another_scene_is_skipped_unread_with_a_note() {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    folder.episode("a", &still(header_of("flat", 1)));
    // Nothing of a skipped episode is checked: not its commit, physics or conditions.
    let mut other = with_conditions(header_of("other", 2), numbers(&[("scene", 1.0)]));
    other.commit = "f".repeat(40);
    other.physics.solver_iterations = 1;
    let whole = bytes(&still(other));
    folder.write("b.episode.msgpack", &whole);
    folder.write("0.episode.msgpack", &whole[..whole.len() - 1]);
    let measurement = measure(&folder, &[scene], false);
    let skipped = |file: &str| Note::EpisodeSkipped {
        file: file.to_owned(),
        scene: "other".to_owned(),
    };
    assert_eq!(
        measurement.notes,
        [skipped("0.episode.msgpack"), skipped("b.episode.msgpack")]
    );
    let message = measurement.notes[0].to_string();
    assert!(message.contains("0.episode.msgpack"), "{message}");
    assert!(message.contains("`other`"), "{message}");
    assert_eq!(measurement.seeds, [1]);
    assert_eq!(value_of(&measurement, 0, "episodes"), Some(1.0));
}

// AC: MP-07.4
#[test]
fn a_broken_episode_is_counted_and_has_no_report() {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    let broken = episode_with(header_of("flat", 1), 30, EndReason::Fell, |n, step| {
        if n == 29 {
            step.parts[0].position[0] = f32::NAN;
        }
    });
    folder.episode("a", &broken);
    folder.episode("b", &still(header_of("flat", 2)));
    let measurement = measure(&folder, &[scene], true);
    assert_eq!(value_of(&measurement, 0, "episodes"), Some(2.0));
    assert_eq!(value_of(&measurement, 0, "broken_episodes"), Some(1.0));
    assert_eq!(value_of(&measurement, 0, "falls"), Some(0.0));
    near(value_of(&measurement, 0, "measured_time"), 0.5);
    assert_eq!(measurement.seeds, [1, 2]);
    let names: Vec<&str> = measurement.reports.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names, ["b.strikes.json"]);
}

// AC: MP-07.4
#[test]
fn the_commit_of_the_episodes_is_a_condition_only_when_it_is_another() {
    let folder = Folder::new();
    let scenes = [folder.scene("flat.scene.ron", &header().scene)];
    folder.episode("a", &still(header()));
    let same = measure(&folder, &scenes, false);
    let named = |m: &Measure| condition(m, "episode_commit").cloned();
    assert!(same.values.iter().all(|m| named(m).is_none()));

    let commit = "f".repeat(40);
    let request = Request {
        scenes: &scenes,
        episodes: folder.path(),
        commit: &commit,
        reports: false,
    };
    let other = run(&request).expect("measured");
    assert_ne!(other.values, []);
    let expected = Some(text(&header().commit));
    assert!(other.values.iter().all(|m| named(m) == expected));
}

// AC: MP-07.4
#[test]
fn a_report_is_valid_and_names_its_episode() {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    folder.episode(
        "a punch",
        &episode_with(header_of("flat", 1), 60, EndReason::Finished, punch),
    );
    folder.episode("rest", &still(header_of("flat", 2)));
    let measurement = measure(&folder, &[scene], true);
    let [(first, punched), (second, rested)] = measurement.reports.as_slice() else {
        panic!("two reports: {:?}", measurement.reports);
    };
    assert_eq!(
        (first.as_str(), second.as_str()),
        ("a punch.strikes.json", "rest.strikes.json")
    );
    assert_eq!(punched.episode, "a punch.episode.msgpack");
    assert_eq!(rested.episode, "rest.episode.msgpack");
    for report in [punched, rested] {
        strike::validate(report).expect("a valid report");
        assert_eq!(report.detection, DETECTION);
        assert_eq!(report.attempts, None);
    }
    let steps: Vec<u32> = punched.strikes.iter().map(|s| s.step).collect();
    assert_eq!(steps, [20]);
    assert_eq!(rested.strikes, []);
    assert_eq!(value_of(&measurement, 0, "strikes"), Some(1.0));
    near(value_of(&measurement, 0, "peak_limb_speed"), 5.0);
}

/// `header`, whose chest strikes as well: a striker without a limb.
pub fn chest_strikes(header: Header) -> Header {
    let mut header = header;
    header.body.parts[index("chest")].roles = Some(vec![Role::Chest, Role::Striker]);
    header
}

// AC: MP-07.4
#[test]
fn a_striker_without_a_limb_gives_one_note_per_scene_and_no_strike_values() {
    let folder = Folder::new();
    let scenes = [
        folder.scene("flat.scene.ron", &header_of("flat", 0).scene),
        folder.scene("walk.scene.ron", &header_of("walk", 0).scene),
    ];
    folder.episode("a", &lifted(chest_strikes(header_of("flat", 1)), 30, 250.0));
    folder.episode("b", &still(chest_strikes(header_of("flat", 2))));
    let another = with_conditions(header_of("flat", 1), numbers(&[("x", 1.0)]));
    folder.episode("c", &still(chest_strikes(another)));
    folder.episode("d", &still(header_of("walk", 1)));
    let measurement = measure(&folder, &scenes, false);
    let expected = Note::StrikesSkipped {
        scene: "flat".to_owned(),
        part: "chest".to_owned(),
    };
    assert_eq!(measurement.notes, [expected]);
    let message = measurement.notes[0].to_string();
    assert!(
        message.contains("`flat`") && message.contains("`chest`"),
        "{message}"
    );
    near(value_of(&measurement, 0, "helper_share"), 25.0);
    for place in [0, 1] {
        assert_eq!(value_of(&measurement, place, "strikes"), None);
    }
    assert_eq!(value_of(&measurement, 2, "strikes"), Some(0.0));
}

/// `header`, whose scene plays one clip with the hash `digit` 64 times.
pub fn with_clip(header: Header, digit: &str) -> Header {
    let mut header = header;
    header.scene.clips = Some(vec![SceneClip {
        file: "clips/synthetic.clip.json".to_owned(),
        start_step: 0,
        from: None,
    }]);
    header.clips = vec![ClipHash {
        sha256: digit.repeat(64),
    }];
    header
}

// AC: MP-07.4
#[test]
fn clips_that_are_not_read_give_one_note_and_no_joint_error() {
    let folder = Folder::new();
    let headers = ["flat", "walk"].map(|scene| with_clip(header_of(scene, 0), "a"));
    let scenes = headers.each_ref().map(|header| {
        let scene = &header.scene;
        folder.scene(&format!("{}.scene.ron", scene.name), scene)
    });
    for header in headers {
        folder.episode(&header.scene.name.clone(), &still(header));
    }
    let measurement = measure(&folder, &scenes, false);
    assert_eq!(measurement.notes, [Note::NoReference]);
    let message = Note::NoReference.to_string();
    assert!(
        message.contains("joint_error") && message.contains("pelvis_drift"),
        "{message}"
    );
    assert_eq!(value_of(&measurement, 0, "compared_time"), Some(0.0));
    for name in ["joint_error", "pelvis_drift"] {
        assert_eq!(value_of(&measurement, 0, name), None);
    }
}
