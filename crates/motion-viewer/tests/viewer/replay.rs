//! Replaying episode files into an `.rrd`. All episodes but the example are synthetic.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use motion_formats::FormatError;
use motion_formats::episode::{EndReason, EpisodeReader};
use motion_record::{FileRecorder, Recorder};
use motion_viewer::error::ViewerError;
use motion_viewer::launch::viewer_command;
use motion_viewer::replay::{Shown, Titled, write_rrd};
use re_log_encoding::Decoder;
use rerun::StoreKind;
use rerun::components::Text;
use rerun::log::LogMsg;
use tempfile::TempDir;

use crate::episodes::busy_step;
use crate::layout::assert_every_view_has_its_camera;
use crate::rows::{Row, at, path, paths, rows_of};
use crate::support::doll_header;

const OLD: &[u8] = b"an older recording";

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/contracts/examples/fall.episode.msgpack")
}

fn folder() -> TempDir {
    tempfile::tempdir().expect("a temporary folder")
}

/// An episode of `steps` steps in `folder`; without an end it is cut off.
fn episode(folder: &TempDir, name: &str, steps: u32, end: Option<EndReason>) -> PathBuf {
    let path = folder.path().join(name);
    let header = doll_header();
    let mut recorder = FileRecorder::create(&path, &header).expect("a new file");
    for n in 0..steps {
        recorder.step(&busy_step(&header, n)).expect("fits");
    }
    if let Some(reason) = end {
        Box::new(recorder).finish(reason).expect("written");
    }
    path
}

/// An episode named `run.msgpack` in `folder`.
fn episode_in(folder: &Path) -> PathBuf {
    let path = folder.join("run.msgpack");
    let header = doll_header();
    let mut recorder = FileRecorder::create(&path, &header).expect("a new file");
    recorder.step(&busy_step(&header, 0)).expect("fits");
    Box::new(recorder)
        .finish(EndReason::Stopped)
        .expect("written");
    path
}

fn file(folder: &TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = folder.path().join(name);
    fs::write(&path, bytes).expect("written");
    path
}

fn shown(path: &Path, steps: u32, end: Option<EndReason>) -> Shown {
    Shown {
        path: path.to_owned(),
        steps,
        end,
    }
}

/// What an `.rrd` holds: its stores, and the rows of the episodes and of the layout.
struct Recording {
    stores: Vec<StoreKind>,
    rows: Vec<Row>,
    layout: Vec<Row>,
}

fn decode(rrd: &Path) -> Recording {
    let reader = BufReader::new(File::open(rrd).expect("the recording exists"));
    let messages: Vec<LogMsg> = Decoder::<LogMsg>::decode_eager(reader)
        .expect("an rrd")
        .collect::<Result<_, _>>()
        .expect("every message decodes");
    let stores = messages
        .iter()
        .filter(|message| matches!(message, LogMsg::SetStoreInfo(_)))
        .map(|message| message.store_id().kind())
        .collect();
    let (rows, layout): (Vec<_>, Vec<_>) = messages
        .into_iter()
        .partition(|message| message.store_id().kind() == StoreKind::Recording);
    Recording {
        stores,
        rows: rows_of(rows),
        layout: rows_of(layout),
    }
}

impl Recording {
    /// The highest step at which the pelvis below `root` is drawn; the start is -1.
    fn last_step(&self, root: &str) -> Option<i64> {
        at(&self.rows, &[root, "body", "pelvis"])
            .iter()
            .filter_map(Row::step)
            .max()
    }

    /// The names of the 3D views.
    fn views(&self) -> Vec<String> {
        self.layout
            .iter()
            .filter(|row| {
                row.get::<Text>("ViewBlueprint:class_identifier")
                    .iter()
                    .any(|class| class.as_str() == "3D")
            })
            .flat_map(|row| row.get::<Text>("ViewBlueprint:display_name"))
            .map(|name| name.to_string())
            .collect()
    }

    fn log(&self, root: &str) -> Vec<String> {
        at(&self.rows, &[root, "log"])
            .iter()
            .flat_map(|row| row.get::<Text>("TextLog:text"))
            .map(|text| text.to_string())
            .collect()
    }
}

fn names_in(folder: &Path) -> BTreeSet<PathBuf> {
    fs::read_dir(folder)
        .expect("a folder")
        .map(|entry| entry.expect("an entry").path())
        .collect()
}

// AC: MP-04.3
#[test]
fn an_episode_becomes_an_rrd() {
    let folder = folder();
    let out = folder.path().join("fall.rrd");
    let mut reader =
        EpisodeReader::new(BufReader::new(File::open(example()).expect("opens"))).expect("valid");
    let steps = u32::try_from(reader.by_ref().count()).expect("few steps");
    let end = reader.end().expect("a whole episode");

    let result = write_rrd(&Titled::by_file_name(&example()), None, &out).expect("written");

    assert_eq!(result, [shown(&example(), steps, Some(end.reason))]);
    let recording = decode(&out);
    assert_eq!(recording.last_step("a"), Some(i64::from(steps) - 1));
    assert_eq!(recording.views(), ["A: fall.episode.msgpack"]);
    let paths = paths(&recording.rows);
    for part in &reader.header().body.parts {
        assert!(paths.contains(&path(&["a", "body", &part.name])));
        assert!(paths.contains(&path(&["a", "ghost", &part.name])));
    }
    for name in ["follow", "log", "helper", "contacts"] {
        assert!(paths.contains(&path(&["a", name])), "{name}");
    }
    assert!(paths.contains(&path(&["a", "plots", "helper_share"])));
    assert!(paths.iter().any(|p| p.starts_with(&path(&["a", "ground"]))));
    assert_eq!(names_in(folder.path()), BTreeSet::from([out]));
}

// AC: MP-04.4
#[test]
fn two_episodes_share_one_recording() {
    let folder = folder();
    let first = episode(&folder, "first run.msgpack", 3, Some(EndReason::Fell));
    let second = episode(&folder, "second.msgpack", 5, Some(EndReason::Finished));
    let out = folder.path().join("both.rrd");

    let result = write_rrd(
        &Titled::by_file_name(&first),
        Some(&Titled::by_file_name(&second)),
        &out,
    )
    .expect("written");

    assert_eq!(
        result,
        [
            shown(&first, 3, Some(EndReason::Fell)),
            shown(&second, 5, Some(EndReason::Finished))
        ]
    );
    let recording = decode(&out);
    let count = |kind| recording.stores.iter().filter(|k| **k == kind).count();
    assert_eq!(count(StoreKind::Recording), 1);
    assert_eq!(recording.last_step("a"), Some(2));
    assert_eq!(recording.last_step("b"), Some(4));
    assert_eq!(
        recording.views(),
        ["A: first run.msgpack", "B: second.msgpack"]
    );
}

// AC: MP-11.1
#[test]
fn the_views_have_the_names_they_are_given() {
    let folder = folder();
    let (one, two) = (folder.path().join("one"), folder.path().join("two"));
    fs::create_dir(&one).expect("created");
    fs::create_dir(&two).expect("created");
    let first = Titled::new(&episode_in(&one), "P08, no learning");
    let second = Titled::new(&episode_in(&two), "P10, learned");
    let out = folder.path().join("named.rrd");

    write_rrd(&first, Some(&second), &out).expect("written");

    assert_eq!(
        decode(&out).views(),
        ["A: P08, no learning", "B: P10, learned"]
    );
}

// AC: MP-04.4
#[test]
fn the_same_file_can_be_shown_twice() {
    let folder = folder();
    let same = episode(&folder, "same.msgpack", 2, Some(EndReason::Stopped));
    let out = folder.path().join("same.rrd");
    let result = write_rrd(
        &Titled::by_file_name(&same),
        Some(&Titled::by_file_name(&same)),
        &out,
    )
    .expect("written");
    let one = shown(&same, 2, Some(EndReason::Stopped));
    assert_eq!(result, [one.clone(), one]);
    let recording = decode(&out);
    assert_eq!(recording.last_step("a"), Some(1));
    assert_eq!(recording.last_step("b"), Some(1));
    assert_eq!(recording.views(), ["A: same.msgpack", "B: same.msgpack"]);
}

#[test]
fn an_episode_that_is_cut_off_is_shown_as_far_as_it_goes() {
    let folder = folder();
    let cut = episode(&folder, "cut.msgpack", 2, None);
    let out = folder.path().join("cut.rrd");
    let result = write_rrd(&Titled::by_file_name(&cut), None, &out).expect("written");
    assert_eq!(result, [shown(&cut, 2, None)]);
    let recording = decode(&out);
    assert_eq!(recording.last_step("a"), Some(1));
    assert_eq!(
        recording.log("a"),
        ["cut off after 2 steps: the recording is incomplete"]
    );
}

#[test]
fn an_episode_without_steps_shows_the_start() {
    let folder = folder();
    let empty = episode(&folder, "empty.msgpack", 0, Some(EndReason::Stopped));
    let out = folder.path().join("empty.rrd");
    let result = write_rrd(&Titled::by_file_name(&empty), None, &out).expect("written");
    assert_eq!(result, [shown(&empty, 0, Some(EndReason::Stopped))]);
    assert_eq!(decode(&out).last_step("a"), Some(-1));
}

// AC: MP-04.3
#[test]
fn the_view_of_one_episode_has_a_camera() {
    let folder = folder();
    let out = folder.path().join("one.rrd");
    write_rrd(&Titled::by_file_name(&example()), None, &out).expect("written");
    assert_every_view_has_its_camera(&decode(&out).layout, 1);
}

// AC: MP-04.4
#[test]
fn the_views_of_two_episodes_have_a_camera_each() {
    let folder = folder();
    let out = folder.path().join("two.rrd");
    write_rrd(
        &Titled::by_file_name(&example()),
        Some(&Titled::by_file_name(&example())),
        &out,
    )
    .expect("written");
    assert_every_view_has_its_camera(&decode(&out).layout, 2);
}

/// The example with another number behind the first `version` key, the one of the envelope.
fn of_version(version: u8) -> Vec<u8> {
    let mut bytes = fs::read(example()).expect("the example");
    let key = b"version";
    let at = bytes
        .windows(key.len())
        .position(|window| window == key)
        .expect("a version")
        + key.len();
    assert_eq!(bytes[at], 1, "the example is of version 1");
    bytes[at] = version;
    bytes
}

/// Replays files that must be refused: the error is of `bad`, and nothing in the folder changes.
fn refused(folder: &TempDir, first: &Path, second: Option<&Path>, bad: &Path) -> FormatError {
    let out = file(folder, "out.rrd", OLD);
    let before = names_in(folder.path());
    let error = write_rrd(
        &Titled::by_file_name(first),
        second.map(Titled::by_file_name).as_ref(),
        &out,
    )
    .expect_err("refused");
    assert_eq!(fs::read(&out).expect("still there"), OLD);
    assert_eq!(names_in(folder.path()), before);
    let text = error.to_string();
    assert!(text.contains(&bad.display().to_string()), "{text}");
    match error {
        ViewerError::Episode { path, source } => {
            assert_eq!(path, bad);
            source
        }
        other => panic!("expected an episode error, got {other:?}"),
    }
}

#[test]
fn a_file_that_is_no_episode_is_refused_and_out_stays_as_it_was() {
    let folder = folder();
    let whole = fs::read(example()).expect("the example");
    let refuse = |bad: &Path| refused(&folder, bad, None, bad);

    let cut = file(&folder, "cut.msgpack", &whole[..40]);
    assert!(matches!(refuse(&cut), FormatError::Incomplete { steps: 0 }));
    let empty = file(&folder, "empty.msgpack", b"");
    assert!(matches!(
        refuse(&empty),
        FormatError::Incomplete { steps: 0 }
    ));
    let newer = file(&folder, "newer.msgpack", &of_version(2));
    assert!(matches!(
        refuse(&newer),
        FormatError::UnsupportedVersion { version: 2, .. }
    ));
    let missing = folder.path().join("missing.msgpack");
    assert!(matches!(refuse(&missing), FormatError::Io(_)));
}

#[test]
fn an_error_in_the_middle_leaves_nothing_behind() {
    let folder = folder();
    let good = episode(&folder, "good.msgpack", 3, Some(EndReason::Fell));
    let mut bytes = fs::read(episode(&folder, "steps.msgpack", 2, None)).expect("written");
    bytes.extend([0xc0; 8]);
    let broken = file(&folder, "broken.msgpack", &bytes);
    for (first, second) in [(&broken, None), (&good, Some(broken.as_path()))] {
        let source = refused(&folder, first, second, &broken);
        assert!(matches!(source, FormatError::Parse { .. }), "{source:?}");
    }
}

#[test]
fn an_old_recording_is_replaced() {
    let folder = folder();
    let out = file(&folder, "out.rrd", OLD);
    write_rrd(&Titled::by_file_name(&example()), None, &out).expect("written");
    assert!(decode(&out).last_step("a").is_some());
    assert_eq!(names_in(folder.path()), BTreeSet::from([out]));
}

#[test]
fn missing_folders_are_created_but_not_for_a_bad_episode() {
    let folder = folder();
    let out = folder.path().join("new/deep folder/out.rrd");
    let missing = folder.path().join("missing.msgpack");
    write_rrd(&Titled::by_file_name(&missing), None, &out).expect_err("no episode");
    assert_eq!(names_in(folder.path()), BTreeSet::new());
    write_rrd(&Titled::by_file_name(&example()), None, &out).expect("written");
    assert!(decode(&out).last_step("a").is_some());
}

#[test]
fn an_out_that_cannot_be_written_is_a_save_error() {
    let folder = folder();
    let occupied = folder.path().join("folder.rrd");
    fs::create_dir(&occupied).expect("created");
    let plain = file(&folder, "plain", b"no folder");
    let before = names_in(folder.path());
    for out in [occupied, plain.join("out.rrd")] {
        match write_rrd(&Titled::by_file_name(&example()), None, &out) {
            Err(ViewerError::Save { path, .. }) => assert_eq!(path, out),
            other => panic!("expected a save error, got {other:?}"),
        }
        assert_eq!(names_in(folder.path()), before);
    }
}

// AC: MP-04.3
#[test]
fn the_viewer_is_started_through_uvx() {
    let rrd = Path::new("my recordings/fall 1.rrd");
    let command = viewer_command(rrd);
    assert_eq!(command.get_program(), "uvx");
    let arguments: Vec<&OsStr> = command.get_args().collect();
    assert_eq!(
        arguments,
        [
            OsStr::new("--from"),
            OsStr::new("rerun-sdk==0.47.0"),
            OsStr::new("rerun"),
            rrd.as_os_str(),
        ]
    );
}
