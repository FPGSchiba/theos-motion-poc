//! Tests of measuring files, the good path (task 7); the errors are in `measure_errors`. Every
//! scene and episode is synthetic: the walker of 500 N, standing at 60 steps per second, with a
//! helper of a known force.

use std::path::PathBuf;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{EndReason, Header, Step};
use motion_formats::results::{self, Machine, Measure, Physics, Results};
use motion_formats::scene::Scene;
use motion_formats::{FormatName, FormatVersion, strike};
use motion_metrics::measure::{
    Episodes, MeasureError, Measurement, Note, Request, SourceError, run,
};
use motion_metrics::{DETECTION, Episode};
use motion_metrics::{PartPose, Reference};

use crate::support::{
    Folder, bytes, chest_strikes, episode_with, fall_in_step, header, header_of, helper, index,
    lifted, numbers, still, with_clip, with_conditions,
};

/// A change that lets the hand strike with 5 m/s in step 20.
fn punch(n: u32, step: &mut Step) {
    if n == 20 {
        step.parts[index("hand")].velocity = [5.0, 0.0, 0.0];
    }
}

fn measure(folder: &Folder, scenes: &[PathBuf], reports: bool) -> Measurement {
    let request = Request {
        scenes,
        episodes: Episodes::Folder(folder.path()),
        reference: &|_| Ok(None),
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

/// [`near`] with the tolerance of the single precision of the records.
fn close(value: Option<f64>, expected: f64) {
    let value = value.expect("the value is written");
    assert!((value - expected).abs() < 1e-4, "{value} vs {expected}");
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
fn episodes_with_equal_seeds_and_different_starts_are_two_runs() {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    let mut moved = header_of("flat", 1);
    moved.start[0].position[0] = 0.1;
    folder.episode("a", &still(header_of("flat", 1)));
    folder.episode("b", &still(moved));
    let measurement = measure(&folder, &[scene], false);
    assert_eq!(value_of(&measurement, 0, "episodes"), Some(2.0));
    assert_eq!(measurement.seeds, [1]);
}

// AC: MP-07.4
#[test]
fn episodes_with_equal_seeds_and_starts_but_other_reward_names_are_two_runs() {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    let mut renamed = header_of("flat", 1);
    renamed.rewards = vec!["other".to_owned()];
    folder.episode("a", &still(header_of("flat", 1)));
    folder.episode("b", &still(renamed));
    let measurement = measure(&folder, &[scene], false);
    assert_eq!(value_of(&measurement, 0, "episodes"), Some(2.0));
    assert_eq!(measurement.seeds, [1]);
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
        episodes: Episodes::Folder(folder.path()),
        reference: &|_| Ok(None),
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
        message.starts_with("episodes of the scene `flat` have no strike values: "),
        "{message}"
    );
    assert!(message.contains("`chest`"), "{message}");
    near(value_of(&measurement, 0, "helper_share"), 25.0);
    for place in [0, 1] {
        assert_eq!(value_of(&measurement, place, "strikes"), None);
    }
    assert_eq!(value_of(&measurement, 2, "strikes"), Some(0.0));
}

/// The pose of every part of the walker at rest.
fn rest() -> Vec<PartPose> {
    header()
        .start
        .iter()
        .map(|state| PartPose {
            position: state.position,
            rotation: state.rotation,
        })
        .collect()
}

/// A reference of 30 steps that all hold `pose`.
fn constant(pose: &[PartPose]) -> Reference {
    Reference::new(vec![Some(pose.to_vec()); 30])
}

/// Two scenes with clips and a still episode of each.
fn with_clips(folder: &Folder) -> [PathBuf; 2] {
    let headers = ["flat", "walk"].map(|scene| with_clip(header_of(scene, 0), "a"));
    let scenes = headers.each_ref().map(|header| {
        let scene = &header.scene;
        folder.scene(&format!("{}.scene.ron", scene.name), scene)
    });
    for header in headers {
        folder.episode(&header.scene.name.clone(), &still(header));
    }
    scenes
}

fn measure_against(
    folder: &Folder,
    scenes: &[PathBuf],
    reference: &dyn Fn(&Header) -> Result<Option<Reference>, SourceError>,
) -> Result<Measurement, MeasureError> {
    run(&Request {
        scenes,
        episodes: Episodes::Folder(folder.path()),
        reference,
        commit: &header().commit,
        reports: false,
    })
}

#[test]
fn a_supplied_reference_gives_joint_error_and_pelvis_drift() {
    let folder = Folder::new();
    let scenes = with_clips(&folder);
    // `flat` is 0.3 and 0.4 aside and 0.5 up: a drift of 0.5 m in the plane, no joint moved against
    // the pelvis. In `walk` only the hand is 0.06 m off, a share of the walker's 6 joints: 1 cm.
    let mut hand = rest();
    hand[index("hand")].position[0] += 0.06;
    let moved: Vec<PartPose> = rest()
        .into_iter()
        .map(|mut part| {
            part.position = [
                part.position[0] + 0.3,
                part.position[1] + 0.5,
                part.position[2] + 0.4,
            ];
            part
        })
        .collect();
    let reference = |header: &Header| {
        let pose = if header.scene.name == "flat" {
            &moved
        } else {
            &hand
        };
        Ok(Some(constant(pose)))
    };
    let measurement = measure_against(&folder, &scenes, &reference).expect("measured");
    let value = |place, name| value_of(&measurement, place, name);
    close(value(0, "joint_error"), 0.0);
    close(value(0, "pelvis_drift"), 50.0);
    close(value(0, "compared_time"), 0.5);
    close(value(1, "joint_error"), 1.0);
    close(value(1, "pelvis_drift"), 0.0);
    assert_eq!(measurement.notes, []);
}

#[test]
fn an_episode_without_a_reference_has_neither_value() {
    let folder = Folder::new();
    let scenes = with_clips(&folder);
    let only_flat = |header: &Header| {
        let pose = rest();
        Ok((header.scene.name == "flat").then(|| constant(&pose)))
    };
    let measurement = measure_against(&folder, &scenes, &only_flat).expect("measured");
    near(value_of(&measurement, 0, "joint_error"), 0.0);
    near(value_of(&measurement, 0, "compared_time"), 0.5);
    for name in ["joint_error", "pelvis_drift", "compared_time"] {
        let other = value_of(&measurement, 1, name);
        assert!(other.is_none() || other == Some(0.0), "{name}: {other:?}");
    }
    assert_eq!(value_of(&measurement, 1, "pelvis_drift"), None);
    assert_eq!(value_of(&measurement, 1, "joint_error"), None);
}

/// An error with a cause, to see that the whole chain is in the message.
#[derive(Debug, thiserror::Error)]
#[error("the outer words")]
struct Outer(#[source] std::io::Error);

fn chained() -> SourceError {
    Box::new(Outer(std::io::Error::other("the inner words")))
}

#[test]
fn a_failing_reference_names_the_episode_and_holds_the_whole_chain() {
    let folder = Folder::new();
    let scenes = with_clips(&folder);
    let failing = |header: &Header| {
        if header.scene.name == "walk" {
            Err(chained())
        } else {
            Ok(None)
        }
    };
    let error = measure_against(&folder, &scenes, &failing).expect_err("the reference fails");
    assert!(
        matches!(&error, MeasureError::Reference { file, .. } if file == "walk.episode.msgpack")
    );
    let message = error.to_string();
    assert!(message.contains("walk.episode.msgpack"), "{message}");
    assert!(
        message.contains("the outer words: the inner words"),
        "{message}"
    );
}

#[test]
fn a_reference_that_does_not_fit_the_body_names_the_episode() {
    let folder = Folder::new();
    let scenes = with_clips(&folder);
    let short = |_: &Header| Ok(Some(Reference::new(vec![Some(rest()[..2].to_vec()); 30])));
    let error = measure_against(&folder, &scenes, &short).expect_err("does not fit");
    assert!(
        error.to_string().contains("flat.episode.msgpack"),
        "{error}"
    );
}

/// The episode a caller makes for `scene`: it punches, so that it has a strike report.
fn played(scene: &Scene) -> Episode {
    episode_with(
        header_of(&scene.name, scene.seed),
        60,
        EndReason::Finished,
        |n, step| {
            step.helper.force = [0.0, 250.0, 0.0];
            punch(n, step);
        },
    )
}

fn scenes_of(folder: &Folder) -> [PathBuf; 2] {
    ["flat", "walk"]
        .map(|name| folder.scene(&format!("{name}.scene.ron"), &header_of(name, 3).scene))
}

#[test]
fn played_episodes_give_the_values_of_the_same_episodes_in_a_folder() {
    let from_files = Folder::new();
    let scenes = scenes_of(&from_files);
    for name in ["flat", "walk"] {
        from_files.episode(name, &played(&header_of(name, 3).scene));
    }
    let reference = |_: &Header| Ok(Some(constant(&rest())));
    let files = run(&Request {
        scenes: &scenes,
        episodes: Episodes::Folder(from_files.path()),
        reference: &reference,
        commit: &header().commit,
        reports: true,
    })
    .expect("measured");
    let make = |scene: &Scene| -> Result<Episode, SourceError> { Ok(played(scene)) };
    let memory = run(&Request {
        scenes: &scenes,
        episodes: Episodes::Played(&make),
        reference: &reference,
        commit: &header().commit,
        reports: true,
    })
    .expect("measured");
    assert_eq!(memory, files);
    let names: Vec<&str> = memory.reports.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names, ["flat.strikes.json", "walk.strikes.json"]);
    assert_eq!(memory.reports[0].1.episode, "flat.episode.msgpack");
    assert_eq!(memory.seeds, [3]);
    assert_eq!(value_of(&memory, 0, "strikes"), Some(1.0));
    near(value_of(&memory, 0, "joint_error"), 0.0);
}

fn run_played(
    scenes: &[PathBuf],
    make: &dyn Fn(&Scene) -> Result<Episode, SourceError>,
) -> Result<Measurement, MeasureError> {
    run(&Request {
        scenes,
        episodes: Episodes::Played(make),
        reference: &|_| Ok(None),
        commit: &header().commit,
        reports: false,
    })
}

#[test]
fn a_failing_scene_names_the_scene_and_holds_the_whole_chain() {
    let folder = Folder::new();
    let scenes = scenes_of(&folder);
    let make = |scene: &Scene| -> Result<Episode, SourceError> {
        if scene.name == "walk" {
            Err(chained())
        } else {
            Ok(played(scene))
        }
    };
    let error = run_played(&scenes, &make).expect_err("a scene fails");
    assert!(matches!(&error, MeasureError::Played { scene, .. } if scene == "walk"));
    let message = error.to_string();
    assert!(message.contains("`walk`"), "{message}");
    assert!(
        message.contains("the outer words: the inner words"),
        "{message}"
    );
}

#[test]
fn an_episode_of_another_scene_than_asked_for_is_an_error_of_that_scene() {
    let folder = Folder::new();
    let scenes = scenes_of(&folder);
    let make =
        |_: &Scene| -> Result<Episode, SourceError> { Ok(played(&header_of("flat", 3).scene)) };
    let error = run_played(&scenes, &make).expect_err("the second is of `flat`");
    assert!(
        matches!(&error, MeasureError::Played { scene, .. } if scene == "walk"),
        "{error}"
    );
}

#[test]
fn the_checks_of_points_hold_for_played_episodes() {
    let folder = Folder::new();
    let scenes = scenes_of(&folder);
    // An episode that ran another scene than the file says.
    let changed = |scene: &Scene| -> Result<Episode, SourceError> {
        let mut header = header_of(&scene.name, scene.seed);
        header.scene.steps += 1;
        Ok(episode_with(header, 30, EndReason::Finished, |_, _| {}))
    };
    let error = run_played(&scenes, &changed).expect_err("the scene changed");
    assert!(
        matches!(&error, MeasureError::SceneChanged { file, keys, .. }
            if file == "flat.episode.msgpack" && keys == &["steps"]),
        "{error:?}"
    );
    // Two episodes with different physics.
    let unequal = |scene: &Scene| -> Result<Episode, SourceError> {
        let mut header = header_of(&scene.name, scene.seed);
        if scene.name == "walk" {
            header.physics.solver_iterations += 1;
        }
        Ok(episode_with(header, 30, EndReason::Finished, |_, _| {}))
    };
    let error = run_played(&scenes, &unequal).expect_err("the physics differ");
    assert!(
        matches!(&error, MeasureError::PhysicsDiffer { .. }),
        "{error:?}"
    );
    // A reserved name among the conditions.
    let reserved = |scene: &Scene| -> Result<Episode, SourceError> {
        let header = with_conditions(
            header_of(&scene.name, scene.seed),
            numbers(&[("part", 1.0)]),
        );
        Ok(episode_with(header, 30, EndReason::Finished, |_, _| {}))
    };
    let error = run_played(&scenes, &reserved).expect_err("a reserved name");
    assert!(
        matches!(&error, MeasureError::ReservedCondition { .. }),
        "{error:?}"
    );
}
