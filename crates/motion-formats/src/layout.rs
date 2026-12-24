//! The observation and action layout (`*.layout.json`): every input and output of a policy, by
//! name, size and unit. See `docs/contracts/layout.md`.
//!
//! A layout that changes needs a new `layout_version`: [`check_exported`] fails for a layout whose
//! exported file of the same name and version differs, and [`export`] writes the new version.

mod export;
mod validate;

use serde::{Deserialize, Serialize};

use crate::envelope::{Format, FormatName, FormatVersion};
use crate::error::FormatError;
use crate::text::{self, JsonStyle};

pub use export::{ExportError, check_exported, export};
pub use validate::validate;

/// What a policy reads and writes, term by term.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// Always `"layout"`.
    pub format: FormatName<Self>,
    /// Always 1: the version of the file format, not of this layout.
    pub version: FormatVersion<Self>,
    /// The layout's name; it becomes part of the file name, so it is `a-z`, `0-9`, `-` and `_`.
    pub name: String,
    /// The version of this layout, from 1.
    pub layout_version: u32,
    /// What the policy reads, in order, before normalisation.
    pub observations: Vec<Observation>,
    /// What the policy writes, in order, in its unit after scaling.
    pub actions: Vec<Action>,
}

/// One term of the observation vector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    /// The term's name.
    pub name: String,
    /// How many numbers it takes; the number of its components.
    pub size: u32,
    /// The unit of every number of the term.
    pub unit: Unit,
    /// A name per number.
    pub components: Vec<String>,
    /// What the term is and what it is relative to.
    pub description: String,
}

/// One term of the action vector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    /// The term's name.
    pub name: String,
    /// How many numbers it takes; the number of its components.
    pub size: u32,
    /// The unit of every number of the term.
    pub unit: Unit,
    /// A name per number.
    pub components: Vec<String>,
    /// The value the policy's output -1 maps to, one per component.
    pub low: Vec<f32>,
    /// The value the policy's output 1 maps to, one per component.
    pub high: Vec<f32>,
    /// What the number is relative to, for example an offset from the clip's angle.
    pub description: String,
}

/// The unit of a term, written as in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    /// Metres.
    #[serde(rename = "m")]
    Metre,
    /// Radians.
    #[serde(rename = "rad")]
    Radian,
    /// Metres per second.
    #[serde(rename = "m/s")]
    MetrePerSecond,
    /// Radians per second.
    #[serde(rename = "rad/s")]
    RadianPerSecond,
    /// Newtons.
    #[serde(rename = "N")]
    Newton,
    /// Newton metres.
    #[serde(rename = "N·m")]
    NewtonMetre,
    /// Kilograms.
    #[serde(rename = "kg")]
    Kilogram,
    /// Seconds.
    #[serde(rename = "s")]
    Second,
    /// No unit.
    #[serde(rename = "1")]
    One,
}

impl Format for Layout {
    const NAME: &'static str = "layout";
    const VERSION: u32 = 1;
    const TYPE_NAME: &'static str = "Layout";
}

impl Layout {
    /// The name of the exported file: `<name>.v<layout_version>.json`.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("{}.v{}.json", self.name, self.layout_version)
    }

    /// Where each observation term starts in the observation vector: the sum of the sizes before.
    #[must_use]
    pub fn observation_offsets(&self) -> Vec<usize> {
        offsets(self.observations.iter().map(|term| term.size))
    }

    /// Where each action term starts in the action vector: the sum of the sizes before.
    #[must_use]
    pub fn action_offsets(&self) -> Vec<usize> {
        offsets(self.actions.iter().map(|term| term.size))
    }

    /// The length of the observation vector, the sum of all sizes (saturating).
    #[must_use]
    pub fn observation_size(&self) -> usize {
        total(self.observations.iter().map(|term| term.size))
    }

    /// The length of the action vector, the sum of all sizes (saturating).
    #[must_use]
    pub fn action_size(&self) -> usize {
        total(self.actions.iter().map(|term| term.size))
    }
}

/// A size as a `usize`; a size a platform cannot hold is the largest number it can.
fn widen(size: u32) -> usize {
    usize::try_from(size).unwrap_or(usize::MAX)
}

fn total(sizes: impl Iterator<Item = u32>) -> usize {
    sizes.fold(0, |sum, size| sum.saturating_add(widen(size)))
}

fn offsets(sizes: impl Iterator<Item = u32>) -> Vec<usize> {
    let mut start = 0_usize;
    sizes
        .map(|size| {
            let here = start;
            start = start.saturating_add(widen(size));
            here
        })
        .collect()
}

/// Reads a layout file from JSON text and validates it.
///
/// # Errors
/// A [`FormatError`] for a parse error, a wrong format or version, or a broken rule.
pub fn load(text: &str) -> Result<Layout, FormatError> {
    let layout = text::load_json::<Layout>(text)?;
    validate(&layout)?;
    Ok(layout)
}

/// Validates a layout and writes it as indented JSON.
///
/// # Errors
/// A [`FormatError`] when the layout is not valid.
pub fn save(layout: &Layout) -> Result<String, FormatError> {
    validate(layout)?;
    text::save_json(layout, JsonStyle::Pretty)
}
