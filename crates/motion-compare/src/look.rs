//! What was said about the ten fixed scenes, P08 next to P10: the values of a `look.json`, and how
//! they are read back.

use std::collections::BTreeMap;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::Measure;

use crate::error::CompareError;
use crate::find::{describe, name_of, text_of};
use crate::inputs::Source;
use crate::recordings::{FIXED_SCENES, Pair, Side};

/// The name of every value of a `look.json`.
const NAME: &str = "prefers_p10";

/// Which of the two is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preference {
    /// The doll without learning.
    P08,
    /// The learned one.
    P10,
    /// Neither.
    NoDifference,
}

impl Preference {
    const ALL: [Self; 3] = [Self::P08, Self::P10, Self::NoDifference];

    /// The answer as the file has it.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::P08 => "P08",
            Self::P10 => "P10",
            Self::NoDifference => "no difference",
        }
    }

    /// 1 for P10, else 0: "no difference" does not prefer P10 either.
    pub(crate) fn number(self) -> f64 {
        match self {
            Self::P10 => 1.0,
            Self::P08 | Self::NoDifference => 0.0,
        }
    }

    fn from_text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|answer| answer.text() == text)
    }
}

/// The values of a `look.json`: the scenes in the given order, then the preference over all.
///
/// A scene's value holds the hashes of its recordings, so that it is clear what was looked at.
#[must_use]
pub fn values(answers: &[(Pair, Preference)], overall: Preference) -> Vec<Measure> {
    let of_scenes = answers.iter().map(|(pair, answer)| {
        let more = [
            ("scene", pair.scene()),
            (hash_key(Side::P08), pair.sha256(Side::P08)),
            (hash_key(Side::P10), pair.sha256(Side::P10)),
        ];
        value(*answer, &more)
    });
    of_scenes.chain([value(overall, &[])]).collect()
}

fn value(answer: Preference, more: &[(&str, &str)]) -> Measure {
    let conditions: BTreeMap<_, _> = [("answer", answer.text())]
        .iter()
        .chain(more)
        .map(|&(name, text)| (name.to_owned(), ConditionValue::Text(text.to_owned())))
        .collect();
    Measure {
        name: NAME.to_owned(),
        value: answer.number(),
        unit: "1".to_owned(),
        conditions: Some(Conditions::new(conditions)),
    }
}

/// The condition with the hash of a side's recording.
fn hash_key(side: Side) -> &'static str {
    match side {
        Side::P08 => "p08_sha256",
        Side::P10 => "p10_sha256",
    }
}

/// What a `look.json` says: an answer for each of the ten scenes and one over all of them.
#[derive(Debug, Clone)]
pub struct Judgement {
    file: String,
    overall: Preference,
    scenes: Vec<Looked>,
}

/// A scene that was looked at, with the hashes of its recordings.
#[derive(Debug, Clone)]
struct Looked {
    scene: &'static str,
    p08_sha256: String,
    p10_sha256: String,
}

impl Judgement {
    /// Reads the judgement of `source`.
    ///
    /// # Errors
    /// A scene that is missing, there twice or unknown, no answer over all scenes or two, a
    /// condition that is missing, and an answer that is unknown or does not fit its number.
    pub fn of(source: &Source) -> Result<Self, CompareError> {
        let (of_scenes, overall): (Vec<_>, Vec<_>) = source
            .results
            .values
            .iter()
            .filter(|value| value.name == NAME)
            .partition(|value| scene_of(value).is_some());
        for scene in of_scenes.iter().filter_map(|value| scene_of(value)) {
            check_known(source, scene)?;
        }
        let scenes = FIXED_SCENES
            .into_iter()
            .map(|scene| Looked::of(source, scene, &of_scenes))
            .collect::<Result<_, _>>()?;
        let overall = only(source, &overall, || format!("`{NAME}` over all scenes"))?;
        Ok(Self {
            file: source.file.clone(),
            overall: answer_of(source, overall)?,
            scenes,
        })
    }

    /// The preference over all scenes, the only one that is judged.
    #[must_use]
    pub fn overall(&self) -> Preference {
        self.overall
    }

    /// How many scenes were looked at.
    #[must_use]
    pub fn scenes(&self) -> usize {
        self.scenes.len()
    }

    /// Whether the judgement was made of these recordings, by their hashes.
    ///
    /// # Errors
    /// The first scene of which another recording was looked at, or that has no pair here.
    pub fn check(&self, pairs: &[Pair]) -> Result<(), CompareError> {
        for looked in &self.scenes {
            let pair = pairs.iter().find(|pair| pair.scene() == looked.scene);
            for (side, sha256) in [
                (Side::P08, looked.p08_sha256.as_str()),
                (Side::P10, looked.p10_sha256.as_str()),
            ] {
                if pair.map(|pair| pair.sha256(side)) != Some(sha256) {
                    return Err(CompareError::OtherRecording {
                        file: self.file.clone(),
                        scene: looked.scene,
                        side: side.name(),
                        key: hash_key(side),
                    });
                }
            }
        }
        Ok(())
    }
}

impl Looked {
    /// The only value of `scene` in `values`, whose answer is checked although nothing reads it.
    fn of(source: &Source, scene: &'static str, values: &[&Measure]) -> Result<Self, CompareError> {
        let fits = |value: &&&Measure| matches!(scene_of(value), Some(ConditionValue::Text(text)) if text == scene);
        let found: Vec<_> = values.iter().filter(fits).copied().collect();
        let value = only(source, &found, || describe(NAME, &[("scene", scene)]))?;
        answer_of(source, value)?;
        Ok(Self {
            scene,
            p08_sha256: text_of(source, value, hash_key(Side::P08))?.to_owned(),
            p10_sha256: text_of(source, value, hash_key(Side::P10))?.to_owned(),
        })
    }
}

fn scene_of(value: &Measure) -> Option<&ConditionValue> {
    value.conditions.as_ref()?.get("scene")
}

fn check_known(source: &Source, scene: &ConditionValue) -> Result<(), CompareError> {
    let name = match scene {
        ConditionValue::Text(text) if FIXED_SCENES.contains(&text.as_str()) => return Ok(()),
        ConditionValue::Text(text) => text.clone(),
        ConditionValue::Number(number) => number.to_string(),
    };
    Err(CompareError::UnknownScene {
        file: source.file.clone(),
        scene: name,
    })
}

/// The only one of `found`, which `describe` names.
fn only<'a>(
    source: &Source,
    found: &[&'a Measure],
    describe: impl Fn() -> String,
) -> Result<&'a Measure, CompareError> {
    let file = source.file.clone();
    match found {
        [value] => Ok(value),
        [] => Err(CompareError::Missing {
            file,
            value: describe(),
        }),
        _ => Err(CompareError::Doubled {
            file,
            value: describe(),
        }),
    }
}

/// The answer of a value, which must be the one that its number says.
fn answer_of(source: &Source, value: &Measure) -> Result<Preference, CompareError> {
    let text = text_of(source, value, "answer")?;
    Preference::from_text(text)
        .filter(|answer| answer.number().total_cmp(&value.value).is_eq())
        .ok_or_else(|| CompareError::Answer {
            file: source.file.clone(),
            value: name_of(value),
            number: value.value,
        })
}
