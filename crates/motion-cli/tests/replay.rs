//! `motion replay`. The viewer is never started: every test saves, or has no `uvx` to find.
//! The episodes are the example of the contract, whole or cut, and copies of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motion_formats::episode::EpisodeReader;
use tempfile::TempDir;

/// The first bytes of every `.rrd` (`RRD_FOURCC` of `re_log_encoding`).
const MAGIC: &[u8] = b"RRF2";

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/contracts/examples/fall.episode.msgpack")
}

fn folder() -> std::io::Result<TempDir> {
    tempfile::tempdir()
}

fn motion(args: &[&Path]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_motion"));
    command.arg("replay").args(args);
    command
}

fn run(command: &mut Command) -> std::io::Result<Output> {
    command.output()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The number of whole steps in an episode file that is cut off.
fn whole_steps(cut: &Path) -> Result<usize, Box<dyn std::error::Error>> {
    let mut reader = EpisodeReader::new(fs::File::open(cut)?)?;
    let steps = reader.by_ref().take_while(Result::is_ok).count();
    assert!(reader.end().is_none(), "the file is not cut off");
    Ok(steps)
}

fn assert_recording(rrd: &Path) -> TestResult {
    let bytes = fs::read(rrd)?;
    assert!(bytes.starts_with(MAGIC), "{} is no rrd", rrd.display());
    assert!(bytes.len() > MAGIC.len());
    Ok(())
}

// AC: MP-04.3
#[test]
fn replay_saves_a_recording() -> TestResult {
    let folder = folder()?;
    let out = folder.path().join("fall.rrd");
    let output = run(&mut motion(&[&example(), Path::new("--save"), &out]))?;
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_recording(&out)?;
    Ok(())
}

// AC: MP-04.3
#[test]
fn replay_saves_a_recording_with_rerun_off() -> TestResult {
    let folder = folder()?;
    let out = folder.path().join("fall.rrd");
    let mut command = motion(&[&example(), Path::new("--save"), &out]);
    let output = run(command.env("RERUN", "off"))?;
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_recording(&out)?;
    Ok(())
}

// AC: MP-04.4
#[test]
fn replay_saves_two_episodes_with_spaces_in_their_names() -> TestResult {
    let folder = folder()?;
    let first = folder.path().join("first episode.msgpack");
    let second = folder.path().join("second episode.msgpack");
    fs::copy(example(), &first)?;
    fs::copy(example(), &second)?;
    let out = folder.path().join("two episodes.rrd");
    let output = run(&mut motion(&[&first, &second, Path::new("--save"), &out]))?;
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_recording(&out)?;
    Ok(())
}

// AC: MP-04.3
#[test]
fn a_cut_episode_is_shown_with_a_warning_that_counts_its_steps() -> TestResult {
    let folder = folder()?;
    let bytes = fs::read(example())?;
    let cut = folder.path().join("cut.msgpack");
    // The cut is inside the last step, so that step does not count.
    fs::write(&cut, &bytes[..bytes.len() - 100])?;
    let steps = whole_steps(&cut)?;
    assert!(steps > 0);
    let out = folder.path().join("cut.rrd");
    let output = run(&mut motion(&[&cut, Path::new("--save"), &out]))?;
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(text.contains("cut.msgpack"), "{text}");
    let count = format!("cut off after {steps} steps");
    assert!(text.contains(&count), "{count}: {text}");
    assert_recording(&out)?;
    Ok(())
}

// AC: MP-04.3
#[test]
fn a_missing_file_is_named() -> TestResult {
    let folder = folder()?;
    let missing = folder.path().join("missing.msgpack");
    let out = folder.path().join("x.rrd");
    let output = run(&mut motion(&[&missing, Path::new("--save"), &out]))?;
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("missing.msgpack"));
    assert!(!out.exists());
    Ok(())
}

// AC: MP-04.3
#[test]
fn an_episode_cut_inside_its_header_is_named_with_the_cause_once() -> TestResult {
    let folder = folder()?;
    let cut = folder.path().join("cut.msgpack");
    fs::write(&cut, &fs::read(example())?[..40])?;
    let out = folder.path().join("x.rrd");
    let output = run(&mut motion(&[&cut, Path::new("--save"), &out]))?;
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(&output);
    assert!(text.contains("cut.msgpack"), "{text}");
    assert_eq!(text.matches("incomplete").count(), 1, "{text}");
    assert!(!out.exists());
    Ok(())
}

// AC: MP-04.3
#[test]
fn saving_onto_an_episode_is_refused_and_leaves_it_as_it_was() -> TestResult {
    let folder = folder()?;
    let copy = folder.path().join("fall.episode.msgpack");
    fs::copy(example(), &copy)?;
    let before = fs::read(&copy)?;
    let output = run(&mut motion(&[&copy, Path::new("--save"), &copy]))?;
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains(".rrd"), "{}", stderr(&output));
    assert_eq!(fs::read(&copy)?, before);
    Ok(())
}

// AC: MP-04.3
#[test]
fn the_extension_rrd_counts_in_any_case() -> TestResult {
    let folder = folder()?;
    let out = folder.path().join("fall.RRD");
    let output = run(&mut motion(&[&example(), Path::new("--save"), &out]))?;
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_recording(&out)?;
    Ok(())
}

// AC: MP-04.3
#[test]
fn without_uvx_the_error_names_uv_and_save() -> TestResult {
    // An empty folder as the whole `PATH`: no `uvx` can be found, whatever is installed.
    let empty = folder()?;
    let mut command = motion(&[&example()]);
    let output = run(command.env("PATH", empty.path()))?;
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(&output);
    assert!(text.contains("uv"), "{text}");
    assert!(text.contains("--save"), "{text}");
    Ok(())
}
