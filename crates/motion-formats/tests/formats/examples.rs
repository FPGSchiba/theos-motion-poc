//! Every example file loads, and saving and loading it again gives the same value.

use std::fmt::Debug;

use motion_formats::{FormatError, body, clip, layout, results, scene};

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

type Check = fn(&str) -> Result<(), String>;

/// One row per example file: its name and what to check.
const EXAMPLES: &[(&str, Check)] = &[
    ("doll.body.ron", |text| {
        round_trip(text, body::load, body::save)
    }),
    ("step.clip.json", |text| {
        round_trip(text, clip::load, clip::save)
    }),
    ("bumps.scene.ron", |text| {
        round_trip(text, scene::load, scene::save)
    }),
    ("reach.layout.json", |text| {
        round_trip(text, layout::load, layout::save)
    }),
    ("sweep.results.json", |text| {
        round_trip(text, results::load, results::save)
    }),
];

// AC: MP-01.8
#[test]
fn every_example_loads_and_survives_a_round_trip() {
    for (name, check) in EXAMPLES {
        if let Err(message) = check(&support::example(name)) {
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
