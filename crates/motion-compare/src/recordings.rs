//! Whether the recordings of the ten fixed scenes belong to the results files, so that no recording
//! of another run, setting or checkpoint stands beside the numbers.
//!
//! The commit of a recording may differ from that of the results: a second run of the same sweep
//! gives the same numbers. The numbers are measured again here, and they are what counts.

mod values;

use std::collections::BTreeMap;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::scene::Scene;
use motion_metrics::Episode;

use crate::error::CompareError;
use crate::find;
use crate::inputs::{Sides, Source, check_same_physics};

/// The names of the ten fixed scenes, in the order in which they are shown.
pub const FIXED_SCENES: [&str; 10] = [
    "walk-flat",
    "walk-bumps-1",
    "walk-bumps-2",
    "walk-bumps-3",
    "walk-bumps-4",
    "walk-bumps-5",
    "walk-shoves-1",
    "walk-shoves-2",
    "walk-shoves-3",
    "walk-punch",
];

/// The name of the recording of `scene` in the folder of a side.
#[must_use]
pub fn file_name(scene: &str) -> String {
    format!("{scene}.episode.msgpack")
}

/// One side of the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The doll that follows the clip without learning, measured in R1.
    P08,
    /// The doll that a learned policy moves, measured in R3.
    P10,
}

impl Side {
    /// The short name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::P08 => "P08",
            Self::P10 => "P10",
        }
    }

    /// The name with what the side is.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::P08 => "P08, no learning",
            Self::P10 => "P10, learned",
        }
    }

    /// The results file of the side.
    pub(crate) fn source(self, sides: &Sides) -> &Source {
        match self {
            Self::P08 => sides.r1(),
            Self::P10 => sides.r3(),
        }
    }

    /// Where the side's results file has the values of `scene`.
    pub(crate) fn point(self, scene: &str) -> Vec<(&'static str, &str)> {
        match self {
            Self::P08 => vec![("scene", scene)],
            Self::P10 => vec![("controller", "policy"), ("scenes", scene)],
        }
    }
}

/// A recording that was read whole.
#[derive(Debug, Clone)]
pub struct Recording {
    /// The path of the file, for messages.
    pub file: String,
    /// The SHA-256 of the file.
    pub sha256: String,
    /// What the file holds.
    pub episode: Episode,
}

/// A scene whose two recordings belong to the results and to each other.
#[derive(Debug, Clone)]
pub struct Pair {
    scene: &'static str,
    p08_sha256: String,
    p10_sha256: String,
    seed: u64,
}

impl Pair {
    /// The name of the scene.
    #[must_use]
    pub fn scene(&self) -> &'static str {
        self.scene
    }

    /// The SHA-256 of the recording of `side`.
    #[must_use]
    pub fn sha256(&self, side: Side) -> &str {
        match side {
            Side::P08 => &self.p08_sha256,
            Side::P10 => &self.p10_sha256,
        }
    }

    /// The seed of the scene, which both recordings have.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }
}

/// Checks that the two recordings of `scene` belong to the results of `sides` and to each other.
///
/// # Errors
/// A recording with other physics settings, of another scene, setting, run or checkpoint, a
/// broken one, or one whose values are not those of the results; and two recordings whose body,
/// clips or scene differ. The helper of the scene may differ, since each side has its own.
pub fn check_pair(
    sides: &Sides,
    scene: &'static str,
    p08: &Recording,
    p10: &Recording,
) -> Result<Pair, CompareError> {
    let both = [(Side::P08, p08), (Side::P10, p10)];
    for (side, recording) in both {
        check_header(sides, side, scene, recording)?;
    }
    check_same_run(p08, p10)?;
    for (side, recording) in both {
        values::check(side.source(sides), &side.point(scene), recording)?;
    }
    Ok(Pair {
        scene,
        p08_sha256: p08.sha256.clone(),
        p10_sha256: p10.sha256.clone(),
        seed: p08.episode.header().scene.seed,
    })
}

fn check_header(
    sides: &Sides,
    side: Side,
    scene: &str,
    recording: &Recording,
) -> Result<(), CompareError> {
    let header = recording.episode.header();
    let r1 = &sides.r1().file;
    check_same_physics(&recording.file, &header.physics, sides.physics(), r1)?;
    if header.scene.name != scene {
        return Err(CompareError::OtherScene {
            file: recording.file.clone(),
            found: header.scene.name.clone(),
            needed: scene.to_owned(),
        });
    }
    match side {
        Side::P08 => check_setting(sides.r1(), &side.point(scene), recording),
        Side::P10 => check_checkpoint(sides.r3(), recording),
    }
}

/// The conditions of P08's recording are those of the scene's values in R1, but for the scene.
fn check_setting(
    r1: &Source,
    point: &[(&str, &str)],
    recording: &Recording,
) -> Result<(), CompareError> {
    let listed = find::one(r1, "falls", point)?;
    let setting: BTreeMap<_, _> = listed
        .conditions
        .iter()
        .flatten()
        .filter(|(name, _)| *name != "scene")
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let setting = Conditions::new(setting);
    let found = recording.episode.header().conditions.as_ref();
    if found == Some(&setting) {
        return Ok(());
    }
    Err(CompareError::OtherSetting {
        file: recording.file.clone(),
        found: found.map_or_else(|| "missing".to_owned(), listing),
        r1_file: r1.file.clone(),
        setting: listing(&setting),
    })
}

/// The conditions in a message: `hip_height 0.9, stiffness 2000`.
fn listing(conditions: &Conditions) -> String {
    let all: Vec<_> = conditions
        .iter()
        .map(|(name, value)| match value {
            ConditionValue::Text(text) => format!("{name} `{text}`"),
            ConditionValue::Number(number) => format!("{name} {number}"),
        })
        .collect();
    all.join(", ")
}

/// P10's controller is the policy whose level R3 names.
fn check_checkpoint(r3: &Source, recording: &Recording) -> Result<(), CompareError> {
    let level = find::one(r3, "level", &[])?;
    let run = find::text_of(r3, level, "run")?;
    let checkpoint = find::number_of(r3, level, "checkpoint")?;
    let needed = format!("policy {run}/{checkpoint}");
    let found = &recording.episode.header().controller;
    if *found == needed {
        return Ok(());
    }
    Err(CompareError::OtherPolicy {
        file: recording.file.clone(),
        found: found.clone(),
        r3_file: r3.file.clone(),
        needed,
    })
}

/// The two recordings show the same body with the same clips in the same scene.
fn check_same_run(p08: &Recording, p10: &Recording) -> Result<(), CompareError> {
    let (a, b) = (p08.episode.header(), p10.episode.header());
    let scenes_equal = without_helper(&a.scene) == without_helper(&b.scene);
    let keys: Vec<_> = [
        ("body", a.body == b.body),
        ("clips", a.clips == b.clips),
        ("scene", scenes_equal),
    ]
    .into_iter()
    .filter_map(|(key, equal)| (!equal).then_some(key))
    .collect();
    if keys.is_empty() {
        return Ok(());
    }
    Err(CompareError::PairDiffers {
        file: p10.file.clone(),
        other: p08.file.clone(),
        keys,
    })
}

fn without_helper(scene: &Scene) -> Scene {
    Scene {
        helper: None,
        ..scene.clone()
    }
}
