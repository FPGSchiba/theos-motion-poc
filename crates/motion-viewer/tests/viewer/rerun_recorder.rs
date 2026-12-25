//! What the rerun recorder writes, read back from a memory stream. Synthetic doll.

use std::collections::BTreeSet;
use std::time::Duration;

use motion_formats::episode::{EndReason, Header};
use motion_record::{RecordError, Recorder};
use motion_viewer::error::ViewerError;
use motion_viewer::rerun_recorder::{RerunRecorder, Side};
use rerun::components::Text;
use rerun::log::LogMsg;
use rerun::sink::{LogSink, SinkFlushError};

use crate::episodes::{busy_step, record};
use crate::rows::{Row, at, memory, path, paths, rows};
use crate::support::{doll_header, rest_step};

const SECOND: i64 = 1_000_000_000;

fn texts(rows: &[Row]) -> Vec<String> {
    at(rows, &["a", "log"])
        .iter()
        .flat_map(|row| row.get::<Text>("TextLog:text"))
        .map(|text| text.to_string())
        .collect()
}

/// The steps of the rows that clear the entity.
fn cleared(rows: &[Row]) -> Vec<Option<i64>> {
    rows.iter()
        .filter(|r| r.is_clear())
        .map(Row::step)
        .collect()
}

fn steps_with(rows: &[Row], component: &str) -> Vec<Option<i64>> {
    rows.iter()
        .filter(|r| r.has(component))
        .map(Row::step)
        .collect()
}

/// The header with other names, `(old, new)`, for some of its parts.
fn renamed(mut header: Header, names: &[(&str, &str)]) -> Header {
    let rename = |name: &mut String| {
        if let Some((_, new)) = names.iter().find(|(old, _)| old == name) {
            *name = (*new).to_owned();
        }
    };
    for part in &mut header.body.parts {
        rename(&mut part.name);
    }
    for joint in &mut header.body.joints {
        rename(&mut joint.parent);
        rename(&mut joint.child);
    }
    for pair in header.body.no_contact.iter_mut().flatten() {
        rename(&mut pair.0);
        rename(&mut pair.1);
    }
    for shove in header.scene.shoves.iter_mut().flatten() {
        rename(&mut shove.part);
    }
    header
}

// AC: MP-04.2
#[test]
fn the_timelines_are_time_and_step_and_nothing_else() {
    let header = doll_header();
    let steps: Vec<_> = (0..60).map(|n| busy_step(&header, n)).collect();
    let rows = record(&header, &steps);
    for row in &rows {
        let names: Vec<_> = row.times.keys().map(String::as_str).collect();
        assert!(
            names.is_empty() || names == ["step", "time"],
            "{}: {names:?}",
            row.path
        );
    }
    let pelvis = at(&rows, &["a", "body", "pelvis"]);
    let times = |row: &Row| (row.times["time"], row.times["step"]);
    assert_eq!(times(&pelvis[0]), (0, -1));
    assert_eq!(times(&pelvis[1]), (16_666_667, 0));
    assert_eq!(times(&pelvis[60]), (SECOND, 59));
    assert_eq!(pelvis.len(), 61);
    // The shape is written once, the pose at every step.
    assert_eq!(steps_with(&pelvis, "Boxes3D:half_sizes"), [Some(-1)]);
    assert_eq!(steps_with(&pelvis, "Transform3D:translation").len(), 61);
}

// AC: MP-04.2
#[test]
fn a_part_that_is_not_finite_disappears_once_and_comes_back() {
    let header = doll_header();
    let mut steps: Vec<_> = (0..4).map(|n| rest_step(&header, n)).collect();
    for step in &mut steps[1..3] {
        step.parts[3].position = [f32::NAN, 0.0, f32::INFINITY];
        step.targets[0].angle = f32::NAN;
        step.helper.force = [f32::NAN; 3];
    }
    let rows = record(&header, &steps);
    let arm = at(&rows, &["a", "body", "arm"]);
    assert_eq!(cleared(&arm), [Some(1)]);
    assert_eq!(steps_with(&arm, "Capsules3D:lengths"), [Some(-1), Some(3)]);
    assert_eq!(
        steps_with(&arm, "Transform3D:translation"),
        [Some(-1), Some(0), Some(3)]
    );
    // The ghost appears at step 0 and is not cleared before it was there.
    let ghost = at(&rows, &["a", "ghost", "hand"]);
    assert_eq!(cleared(&ghost), [Some(1)]);
    assert_eq!(
        steps_with(&ghost, "Ellipsoids3D:half_sizes"),
        [Some(0), Some(3)]
    );
    assert_eq!(
        cleared(&at(&rows, &["a", "plots", "helper_share"])),
        [Some(1)]
    );
    assert_eq!(cleared(&at(&rows, &["a", "body", "pelvis"])).len(), 0);
    for row in &rows {
        assert!(row.is_finite(), "{row:?}");
    }
    let notes = texts(&rows);
    assert!(notes.contains(&"body `arm`: not finite from step 1".to_owned()));
}

// AC: MP-04.2
#[test]
fn a_pelvis_that_is_not_finite_keeps_the_last_point_to_follow() {
    let header = doll_header();
    let mut steps: Vec<_> = (0..3).map(|n| rest_step(&header, n)).collect();
    steps[1].parts[0].position = [f32::NAN; 3];
    let follow = at(&record(&header, &steps), &["a", "follow"]);
    assert_eq!(cleared(&follow).len(), 0);
    assert_eq!(
        steps_with(&follow, "Transform3D:translation"),
        [Some(-1), Some(0), Some(2)]
    );
}

// AC: MP-04.2
#[test]
fn arrows_and_contacts_are_cleared_once_when_they_end() {
    let header = doll_header();
    let steps = [
        rest_step(&header, 0),
        busy_step(&header, 1),
        rest_step(&header, 2),
        rest_step(&header, 3),
        busy_step(&header, 4),
    ];
    let rows = record(&header, &steps);
    for entity in ["helper", "contacts"] {
        let written = at(&rows, &["a", entity]);
        assert_eq!(cleared(&written), [Some(2)], "{entity}");
        assert_eq!(
            steps_with(&written, "Arrows3D:vectors"),
            [Some(1), Some(4)],
            "{entity}"
        );
    }
}

// AC: MP-04.2
#[test]
fn part_names_with_special_characters_are_one_entity_each() {
    let names = [("chest", "arm/left"), ("arm", "arm left"), ("hand", "Ärm")];
    let header = renamed(doll_header(), &names);
    let rows = record(&header, &[rest_step(&header, 0)]);
    let body = path(&["a", "body"]);
    let found: BTreeSet<String> = paths(&rows)
        .iter()
        .filter(|p| p.is_descendant_of(&body))
        .map(|p| {
            assert!(p.is_child_of(&body), "{p}");
            p.last().expect("a name").unescaped_str().to_owned()
        })
        .collect();
    let expected: BTreeSet<String> = ["pelvis", "head", "arm/left", "arm left", "Ärm"]
        .map(str::to_owned)
        .into();
    assert_eq!(found, expected);
}

// AC: MP-04.4
#[test]
fn two_recorders_share_a_stream_without_mixing() {
    let first = doll_header();
    let mut second = doll_header();
    second.physics.steps_per_second = 30;
    let (stream, storage) = memory();
    let mut a = RerunRecorder::new(stream.clone(), Side::A, &first).expect("valid");
    let mut b = RerunRecorder::new(stream, Side::B, &second).expect("valid");
    for n in 0..2 {
        a.step(&rest_step(&first, n)).expect("fits");
        b.step(&rest_step(&second, n)).expect("fits");
    }
    Box::new(a).finish(EndReason::Finished).expect("ends");
    Box::new(b).finish(EndReason::Finished).expect("ends");
    let rows = rows(&storage);
    let (a, b) = (path(&["a"]), path(&["b"]));
    assert!(
        rows.iter()
            .all(|r| r.path.starts_with(&a) || r.path.starts_with(&b))
    );
    let times = |side| -> Vec<i64> {
        at(&rows, &[side, "body", "pelvis"])
            .iter()
            .map(|r| r.times["time"])
            .collect()
    };
    assert_eq!(times("a"), [0, 16_666_667, 33_333_333]);
    assert_eq!(times("b"), [0, 33_333_333, 66_666_667]);
}

// AC: MP-04.4
#[test]
fn two_episodes_with_different_bodies_show_the_parts_of_their_own() {
    let first = doll_header();
    let second = renamed(doll_header(), &[("arm", "wing"), ("hand", "claw")]);
    let (stream, storage) = memory();
    let sides = [("a", Side::A, &first), ("b", Side::B, &second)];
    for (_, side, header) in sides {
        let mut recorder = RerunRecorder::new(stream.clone(), side, header).expect("valid");
        recorder.step(&rest_step(header, 0)).expect("fits");
        Box::new(recorder).finish(EndReason::Fell).expect("ends");
    }
    let found = paths(&rows(&storage));
    for (root, _, header) in sides {
        for group in ["body", "ghost"] {
            let group = path(&[root, group]);
            let shown: BTreeSet<_> = found
                .iter()
                .filter(|p| p.is_descendant_of(&group))
                .cloned()
                .collect();
            let parts = header.body.parts.iter();
            let own = parts.map(|part| group.join(&path(&[&part.name]))).collect();
            assert_eq!(shown, own, "{group}");
        }
    }
}

// AC: MP-04.2
#[test]
fn a_step_that_does_not_fit_kills_the_recorder() {
    let header = doll_header();
    let (stream, storage) = memory();
    let mut recorder = RerunRecorder::new(stream, Side::A, &header).expect("valid");
    let mut wrong = rest_step(&header, 0);
    wrong.parts.pop();
    let Err(RecordError::Viewer(source)) = recorder.step(&wrong) else {
        panic!("a step that does not fit was taken");
    };
    assert!(matches!(
        source.downcast_ref::<ViewerError>(),
        Some(ViewerError::StepDoesNotFit { step: 0 })
    ));
    let before = rows(&storage).len();
    assert_ne!(before, 0);
    assert!(matches!(
        recorder.step(&rest_step(&header, 0)),
        Err(RecordError::Dead)
    ));
    assert!(matches!(
        Box::new(recorder).finish(EndReason::Fell),
        Err(RecordError::Dead)
    ));
    assert_eq!(rows(&storage).len(), 0);
}

// AC: MP-04.2
#[test]
fn a_header_that_breaks_a_rule_is_a_viewer_error() {
    let mut header = doll_header();
    header.physics.steps_per_second = 0;
    let (stream, _storage) = memory();
    let Err(RecordError::Viewer(source)) = RerunRecorder::new(stream, Side::A, &header) else {
        panic!("an invalid header was taken");
    };
    assert!(matches!(
        source.downcast_ref::<ViewerError>(),
        Some(ViewerError::Format(_))
    ));
}

// AC: MP-04.2
#[test]
fn the_end_is_in_the_text_log() {
    let header = doll_header();
    let steps = [rest_step(&header, 0), rest_step(&header, 1)];
    let rows = record(&header, &steps);
    assert_eq!(texts(&rows), ["ended: fell after 2 steps"]);
    assert_eq!(at(&rows, &["a", "log"])[0].step(), Some(1));

    let (stream, storage) = memory();
    let mut recorder = RerunRecorder::new(stream, Side::A, &header).expect("valid");
    recorder.step(&steps[0]).expect("fits");
    recorder.finish_cut_off().expect("a memory stream");
    assert_eq!(
        texts(&crate::rows::rows(&storage)),
        ["cut off after 1 steps: the recording is incomplete"]
    );
}

/// A sink that loses everything and says so when it is flushed.
struct Broken;

impl LogSink for Broken {
    fn send(&self, _: LogMsg) {}

    fn flush_blocking(&self, _: Duration) -> Result<(), SinkFlushError> {
        Err(SinkFlushError::failed("the disk is full"))
    }
}

// AC: MP-04.2
#[test]
fn a_flush_that_fails_is_an_error_of_finish() {
    let header = doll_header();
    let (stream, _storage) = memory();
    stream.set_sink(Box::new(Broken));
    let mut recorder = RerunRecorder::new(stream, Side::A, &header).expect("valid");
    recorder.step(&rest_step(&header, 0)).expect("fits");
    let Err(RecordError::Viewer(source)) = Box::new(recorder).finish(EndReason::Fell) else {
        panic!("a failed flush went unnoticed");
    };
    assert!(matches!(
        source.downcast_ref::<ViewerError>(),
        Some(ViewerError::Flush(_))
    ));
}

// AC: MP-04.2
#[test]
fn a_recorder_moved_between_threads_writes_the_right_times() {
    let header = doll_header();
    let (stream, storage) = memory();
    // Times that this thread sets for itself do not matter either.
    stream.set_time_sequence("step", 77);
    let mut recorder: Box<dyn Recorder> =
        Box::new(RerunRecorder::new(stream, Side::A, &header).expect("valid"));
    for n in 0..3 {
        let step = rest_step(&header, n);
        recorder = std::thread::spawn(move || {
            recorder.step(&step).expect("fits");
            recorder
        })
        .join()
        .expect("the thread ends");
    }
    recorder.finish(EndReason::Stopped).expect("ends");
    let pelvis = at(&rows(&storage), &["a", "body", "pelvis"]);
    let times: Vec<_> = pelvis
        .iter()
        .map(|r| (r.times["time"], r.times["step"]))
        .collect();
    assert_eq!(
        times,
        [(0, -1), (16_666_667, 0), (33_333_333, 1), (SECOND / 20, 2)]
    );
}
