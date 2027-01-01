//! One scene with its two recordings and the results, to be changed by a test.

use motion_compare::CompareError;
use motion_compare::recordings::{Pair, Recording, Side, check_pair, file_name};
use motion_formats::episode::Header;
use motion_formats::results::Results;
use motion_metrics::Episode;

use super::change::sides;
use super::episodes::episode;
use super::results::Files;

/// The two recordings of one scene and the results, to be changed by a test.
pub struct Case {
    pub scene: &'static str,
    pub files: Files,
    pub p08: Recording,
    pub p10: Recording,
}

impl Case {
    /// A case that passes.
    pub fn of(scene: &'static str) -> Self {
        let recording = |side: Side, digit: &str| Recording {
            file: format!("{}/{}", side.name(), file_name(scene)),
            sha256: digit.repeat(64),
            episode: episode(scene, side),
        };
        Self {
            scene,
            files: Files::of_episodes(),
            p08: recording(Side::P08, "8"),
            p10: recording(Side::P10, "a"),
        }
    }

    pub fn check(self) -> Result<Pair, CompareError> {
        let sides = sides(self.files.r1, self.files.r3)?;
        check_pair(&sides, self.scene, &self.p08, &self.p10)
    }

    /// The recording of a side, and the results file it belongs to with the scene's point in it.
    pub fn side(&mut self, side: Side) -> (&mut Recording, &mut Results, Vec<(&str, &str)>) {
        match side {
            Side::P08 => (
                &mut self.p08,
                &mut self.files.r1,
                vec![("scene", self.scene)],
            ),
            Side::P10 => (
                &mut self.p10,
                &mut self.files.r3,
                vec![("controller", "policy"), ("scenes", self.scene)],
            ),
        }
    }
}

pub const BOTH: [Side; 2] = [Side::P08, Side::P10];

/// Changes the header of a recording.
pub fn edit(recording: &mut Recording, change: impl FnOnce(&mut Header)) {
    let old = &recording.episode;
    let mut header = old.header().clone();
    change(&mut header);
    recording.episode = Episode::new(header, old.steps().to_vec(), old.end().reason).unwrap();
}

/// Asserts that the changed case is refused, with every one of `words` in the message.
pub fn assert_refused(scene: &'static str, change: impl FnOnce(&mut Case), words: &[&str]) {
    let mut case = Case::of(scene);
    change(&mut case);
    let message = match case.check() {
        Ok(_) => panic!("nothing was refused; expected {words:?}"),
        Err(error) => error.to_string(),
    };
    for word in words {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }
}

/// The name that messages have for the recording of a side.
pub fn file_of(side: Side, scene: &str) -> String {
    format!("{}/{scene}.episode.msgpack", side.name())
}
