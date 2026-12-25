//! The file recorder, on real files in a temporary folder.

use std::fs::{self, File};
use std::io::BufReader;

use crate::support::example;
use motion_formats::FormatError;
use motion_formats::episode::{EndReason, EpisodeReader, EpisodeWriter, Step};
use motion_record::{FileRecorder, RecordError, Recorder};

/// The bytes the writer makes of an episode.
fn encoded(header: &motion_formats::episode::Header, steps: &[Step], reason: EndReason) -> Vec<u8> {
    let mut writer = EpisodeWriter::new(Vec::new(), header).expect("valid header");
    for step in steps {
        writer.step(step).expect("valid step");
    }
    writer.finish(reason).expect("finish")
}

fn read_back(path: &std::path::Path) -> Result<(Vec<Step>, Option<EndReason>), FormatError> {
    let mut reader = EpisodeReader::new(BufReader::new(File::open(path)?))?;
    let steps = reader.by_ref().collect::<Result<Vec<_>, _>>()?;
    Ok((steps, reader.end().map(|end| end.reason)))
}

fn incomplete_after(path: &std::path::Path) -> Option<u32> {
    match read_back(path) {
        Err(FormatError::Incomplete { steps }) => Some(steps),
        _ => None,
    }
}

// AC: MP-04.2
#[test]
fn an_episode_reads_back_bit_for_bit() {
    let (header, mut steps) = example();
    steps[0].parts[0].position = [f32::from_bits(0x7fc0_1234), f32::INFINITY, -0.0];
    steps[1].parts[0].velocity = [f32::NEG_INFINITY, -0.0, f32::from_bits(0xffc0_0042)];
    steps[1].helper.force = [f32::from_bits(0x7fa0_0001), 0.0, -0.0];
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("a.episode.msgpack");
    let mut recorder: Box<dyn Recorder> =
        Box::new(FileRecorder::create(&path, &header).expect("created"));
    for step in &steps {
        recorder.step(step).expect("step");
    }
    recorder.finish(EndReason::Fell).expect("finish");
    let expected = encoded(&header, &steps, EndReason::Fell);
    assert_eq!(fs::read(&path).expect("read"), expected);
    let (read, reason) = read_back(&path).expect("reads");
    assert_eq!(reason, Some(EndReason::Fell));
    let again = encoded(&header, &read, EndReason::Fell);
    assert_eq!(again, expected, "the re-encoded bytes are the same");
}

// AC: MP-04.2
#[test]
fn missing_folders_are_created() {
    let (header, _) = example();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("a").join("b").join("e.episode.msgpack");
    FileRecorder::create(&path, &header).expect("created");
    assert!(path.is_file());
}

// AC: MP-04.2
#[test]
fn an_existing_path_is_refused_and_left_alone() {
    let (header, _) = example();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("e.episode.msgpack");
    fs::write(&path, b"precious").expect("write");
    let error = FileRecorder::create(&path, &header).expect_err("refused");
    assert!(
        matches!(&error, RecordError::File { path: p, source: FormatError::Io(_) } if *p == path)
    );
    assert_eq!(fs::read(&path).expect("read"), b"precious");
}

// AC: MP-04.2
#[test]
fn an_invalid_header_leaves_no_file() {
    let (mut header, _) = example();
    header.start.pop();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("new").join("e.episode.msgpack");
    let error = FileRecorder::create(&path, &header).expect_err("refused");
    assert!(matches!(
        error,
        RecordError::File {
            source: FormatError::Invalid(_),
            ..
        }
    ));
    assert!(!path.exists());
    assert!(!dir.path().join("new").exists(), "no folder was made");
}

// AC: MP-04.2
#[test]
fn a_refused_step_makes_the_recorder_dead_and_the_file_incomplete() {
    let (header, steps) = example();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("e.episode.msgpack");
    let mut recorder = FileRecorder::create(&path, &header).expect("created");
    recorder.step(&steps[0]).expect("first");
    let error = recorder.step(&steps[2]).expect_err("wrong number");
    assert!(matches!(
        error,
        RecordError::File {
            source: FormatError::Invalid(_),
            ..
        }
    ));
    assert!(matches!(recorder.step(&steps[1]), Err(RecordError::Dead)));
    assert!(matches!(
        Box::new(recorder).finish(EndReason::Fell),
        Err(RecordError::Dead)
    ));
    assert_eq!(incomplete_after(&path), Some(1));
}

// AC: MP-04.2
#[test]
fn a_recorder_dropped_without_finish_leaves_an_incomplete_episode() {
    let (header, steps) = example();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("e.episode.msgpack");
    let mut recorder = FileRecorder::create(&path, &header).expect("created");
    recorder.step(&steps[0]).expect("first");
    recorder.step(&steps[1]).expect("second");
    drop(recorder);
    assert_eq!(incomplete_after(&path), Some(2));
}

// AC: MP-04.2
#[test]
fn an_episode_without_steps_is_whole() {
    let (header, _) = example();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("e.episode.msgpack");
    let recorder = FileRecorder::create(&path, &header).expect("created");
    Box::new(recorder)
        .finish(EndReason::Stopped)
        .expect("finish");
    let (steps, reason) = read_back(&path).expect("reads");
    assert_eq!(steps.len(), 0);
    assert_eq!(reason, Some(EndReason::Stopped));
}

// AC: MP-04.2
#[test]
fn a_path_below_a_file_gives_file_with_that_path() {
    let (header, _) = example();
    let dir = tempfile::tempdir().expect("temp dir");
    let blocker = dir.path().join("blocker");
    fs::write(&blocker, b"x").expect("write");
    let path = blocker.join("e.episode.msgpack");
    let error = FileRecorder::create(&path, &header).expect_err("cannot create");
    assert!(matches!(&error, RecordError::File { path: p, .. } if *p == path));
}
