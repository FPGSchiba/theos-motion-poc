//! Every example file loads, and saving and loading it again gives the same value.

use std::fmt::Debug;

use motion_formats::episode::{EpisodeReader, EpisodeWriter};
use motion_formats::{FormatError, body, clip, layout, results, scene, strike};

use crate::support;

/// Loads `text`, saves it, loads the saved text and compares the two values.
fn round_trip<T: PartialEq + Debug>(
    text: &str,
    load: fn(&str) -> Result<T, FormatError>,
    save: fn(&T) -> Result<String, FormatError>,
) -> Result<(), String> {
    let first = load(text).map_err(|e| e.to_string())?;
    let saved = save(&first).map_err(|e| e.to_string())?;
    let second = load(&saved).map_err(|e| format!("the saved text: {e}"))?;
    if first == second {
        Ok(())
    } else {
        Err("the value changed on the way".to_owned())
    }
}

/// Reads an episode, writes its records again and compares the two files byte for byte.
fn episode_round_trip(bytes: &[u8]) -> Result<(), String> {
    let mut reader = EpisodeReader::new(bytes).map_err(|e| e.to_string())?;
    let mut writer = EpisodeWriter::new(Vec::new(), reader.header()).map_err(|e| e.to_string())?;
    for step in reader.by_ref() {
        writer
            .step(&step.map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    }
    let end = reader.end().ok_or("the example has no end")?;
    let written = writer.finish(end.reason).map_err(|e| e.to_string())?;
    if written == bytes {
        Ok(())
    } else {
        Err("the bytes changed on the way".to_owned())
    }
}

/// A check of a text file, as a check of the bytes of a file.
fn text(check: fn(&str) -> Result<(), String>, bytes: &[u8]) -> Result<(), String> {
    check(std::str::from_utf8(bytes).map_err(|e| e.to_string())?)
}

type Check = fn(&[u8]) -> Result<(), String>;

/// One row per example file: its name and what to check.
const EXAMPLES: &[(&str, Check)] = &[
    ("doll.body.ron", |bytes| {
        text(|t| round_trip(t, body::load, body::save), bytes)
    }),
    ("step.clip.json", |bytes| {
        text(|t| round_trip(t, clip::load, clip::save), bytes)
    }),
    ("bumps.scene.ron", |bytes| {
        text(|t| round_trip(t, scene::load, scene::save), bytes)
    }),
    ("reach.layout.json", |bytes| {
        text(|t| round_trip(t, layout::load, layout::save), bytes)
    }),
    ("punch.strikes.json", |bytes| {
        text(|t| round_trip(t, strike::load, strike::save), bytes)
    }),
    ("fall.episode.msgpack", episode_round_trip),
    ("sweep.results.json", |bytes| {
        text(|t| round_trip(t, results::load, results::save), bytes)
    }),
];

// AC: MP-01.8
#[test]
fn every_example_loads_and_survives_a_round_trip() {
    for (name, check) in EXAMPLES {
        if let Err(message) = check(&support::example_bytes(name)) {
            panic!("{name}: {message}");
        }
    }
}

// AC: MP-01.8
#[test]
fn every_file_in_the_examples_folder_has_a_row() {
    let folder = support::contracts_dir().join("examples");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&folder).expect("the examples folder exists") {
        let name = entry
            .expect("a readable entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        if !EXAMPLES.iter().any(|(listed, _)| *listed == name) {
            missing.push(name);
        }
    }
    assert!(missing.is_empty(), "examples without a row: {missing:?}");
}
