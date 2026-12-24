//! The joint map: which bone of a source skeleton is which part of the body, and how the bone's
//! axes lie against the part's (§5.2 of the phase spec). One RON file per source skeleton.

use glam::{DMat3, DQuat, DVec3};
use serde::Deserialize;

use crate::ron_file::{self, FileError};

/// The only version of the file there is.
const VERSION: u32 = 1;
/// How far `x` and `y` may be from perpendicular, in degrees.
const PERPENDICULAR_TOLERANCE: f64 = 1.0;

/// A joint map.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointMap {
    /// Always 1.
    pub version: u32,
    /// The height of the source's ankle above the ground when standing, in m.
    pub ankle_height: f64,
    /// One entry for every part of the body.
    pub parts: Vec<PartMap>,
}

/// The bone of one part.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartMap {
    /// The part of the body.
    pub part: String,
    /// The bone of the source.
    pub bone: String,
    /// The direction of the part's X axis in the T-pose, written in the bone's own axes.
    pub x: [f64; 3],
    /// The direction of the part's Y axis in the T-pose, written in the bone's own axes.
    pub y: [f64; 3],
}

/// Why a joint map was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MapError {
    /// The file does not parse, or has an unknown or missing key.
    #[error("{0}")]
    File(#[from] FileError),
    /// The version is not 1.
    #[error("{}`version` is {found}, only 1 is known", at(*line))]
    Version {
        /// The version in the file.
        found: u32,
        /// The line of the key.
        line: Option<usize>,
    },
    /// `ankle_height` is not a finite number.
    #[error("{}`ankle_height` must be a finite number", at(*line))]
    AnkleHeight {
        /// The line of the key.
        line: Option<usize>,
    },
    /// A part is listed twice.
    #[error("{}part `{part}` is listed twice", at(*line))]
    Duplicate {
        /// The part.
        part: String,
        /// The line of the second entry.
        line: Option<usize>,
    },
    /// A number of `x` or `y` is NaN or infinite.
    #[error("{}part `{part}` has a number that is not finite", at(*line))]
    NotFinite {
        /// The part.
        part: String,
        /// The line of the entry.
        line: Option<usize>,
    },
    /// `x` or `y` has length 0.
    #[error("{}part `{part}`: `{key}` is the zero vector", at(*line))]
    ZeroVector {
        /// The part.
        part: String,
        /// `x` or `y`.
        key: &'static str,
        /// The line of the entry.
        line: Option<usize>,
    },
    /// `x` and `y` are not perpendicular within 1 degree.
    #[error(
        "{}part `{part}`: `x` and `y` are {degrees:.2} degrees apart, they must be 90 within 1",
        at(*line)
    )]
    NotPerpendicular {
        /// The part.
        part: String,
        /// The angle between them, in degrees.
        degrees: f64,
        /// The line of the entry.
        line: Option<usize>,
    },
}

fn at(line: Option<usize>) -> String {
    line.map_or_else(String::new, |l| format!("line {l}: "))
}

impl JointMap {
    /// Reads a joint map from RON text and checks it.
    ///
    /// # Errors
    /// A [`MapError`] naming the line or the part.
    pub fn load(text: &str) -> Result<Self, MapError> {
        let map: Self = ron_file::read(text)?;
        map.validate(text)?;
        Ok(map)
    }

    fn validate(&self, text: &str) -> Result<(), MapError> {
        if self.version != VERSION {
            return Err(MapError::Version {
                found: self.version,
                line: line_of(text, "version", None, 0),
            });
        }
        if !self.ankle_height.is_finite() {
            return Err(MapError::AnkleHeight {
                line: line_of(text, "ankle_height", None, 0),
            });
        }
        for (index, entry) in self.parts.iter().enumerate() {
            let earlier = self.parts[..index]
                .iter()
                .filter(|p| p.part == entry.part)
                .count();
            let line = line_of(text, "part", Some(&entry.part), earlier);
            if earlier > 0 {
                return Err(MapError::Duplicate {
                    part: entry.part.clone(),
                    line,
                });
            }
            entry.validate(line)?;
        }
        Ok(())
    }
}

impl PartMap {
    fn validate(&self, line: Option<usize>) -> Result<(), MapError> {
        let part = || self.part.clone();
        let lengths = [DVec3::from(self.x).length(), DVec3::from(self.y).length()];
        if !self.x.iter().chain(&self.y).all(|n| n.is_finite())
            || !lengths.iter().all(|l| l.is_finite())
        {
            return Err(MapError::NotFinite { part: part(), line });
        }
        for (key, v) in [("x", DVec3::from(self.x)), ("y", DVec3::from(self.y))] {
            if v.length() == 0.0 {
                return Err(MapError::ZeroVector {
                    part: part(),
                    key,
                    line,
                });
            }
        }
        let cosine = DVec3::from(self.x)
            .normalize()
            .dot(DVec3::from(self.y).normalize());
        let degrees = libm::acos(cosine.clamp(-1.0, 1.0)).to_degrees();
        if (degrees - 90.0).abs() > PERPENDICULAR_TOLERANCE {
            return Err(MapError::NotPerpendicular {
                part: part(),
                degrees,
                line,
            });
        }
        Ok(())
    }

    /// The fixed turn `C` of the part: its columns are `x`, `y` made square to `x` exactly, and
    /// their cross product. A part's world rotation is its bone's world rotation times `C`.
    #[must_use]
    pub fn turn(&self) -> DQuat {
        let x = DVec3::from(self.x).normalize();
        let y_raw = DVec3::from(self.y);
        let y = (y_raw - x * y_raw.dot(x)).normalize();
        DQuat::from_mat3(&DMat3::from_cols(x, y, x.cross(y))).normalize()
    }
}

/// The line (from 1) of the `nth` (from 0) place in the text where `key` is followed by `:`
/// and, when `value` is given, by that quoted string. Comments (`//` to the end of a line) are
/// ignored. Two such places on one line are both on that line.
fn line_of(text: &str, key: &str, value: Option<&str>, nth: usize) -> Option<usize> {
    let mut seen = 0;
    for (index, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or(line);
        let here = places(code, key, value);
        if seen + here > nth {
            return Some(index + 1);
        }
        seen += here;
    }
    None
}

/// How often `key`, spaces, `:`, spaces and the quoted `value` follow each other in `code`.
fn places(code: &str, key: &str, value: Option<&str>) -> usize {
    code.match_indices(key)
        .filter(|(at, _)| {
            let before = code[..*at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                return false;
            }
            let Some(rest) = code[at + key.len()..].trim_start().strip_prefix(':') else {
                return false;
            };
            value.is_none_or(|v| rest.trim_start().starts_with(&format!("\"{v}\"")))
        })
        .count()
}
