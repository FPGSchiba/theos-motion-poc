//! Tests of measuring against references and of played episodes (task 7), the good path and the
//! errors of both. Every scene and episode is synthetic, as in `measure`.

use std::path::PathBuf;

use motion_formats::episode::{EndReason, Header};
use motion_formats::scene::Scene;
use motion_metrics::measure::{Episodes, MeasureError, Measurement, Request, SourceError, run};
use motion_metrics::{Episode, PartPose, Reference};

use super::measure::{close, near, punch, value_of};
use crate::support::{
    Folder, episode_with, header, header_of, index, numbers, still, with_clip, with_conditions,
};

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
    // Nothing was compared, and the time is written as exactly zero seconds.
    assert_eq!(value_of(&measurement, 1, "compared_time"), Some(0.0));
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
