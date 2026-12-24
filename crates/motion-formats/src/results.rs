//! The results format (`docs/results/*.json`): the command, commit, machine, physics settings and
//! measured values of one run. See `docs/contracts/results.md`.
//!
//! Results are committed and may come from long runs, so a new version of the format keeps this
//! type as it is and the validator goes on accepting every version it ever had.

mod validate;

use serde::{Deserialize, Serialize};

use crate::conditions::Conditions;
use crate::envelope::{Format, FormatName, FormatVersion};
use crate::error::FormatError;
use crate::physics::PhysicsSettings;
use crate::text::{self, JsonStyle};

pub use validate::validate;

/// The measured values of one run, with everything needed to repeat it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Results {
    /// Always `"results"`.
    pub format: FormatName<Self>,
    /// Always 1.
    pub version: FormatVersion<Self>,
    /// The result question the numbers answer; left out for numbers that answer none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<Question>,
    /// The command line as typed.
    pub command: String,
    /// The full git commit the run was made at.
    pub commit: String,
    /// Whether tracked files had changes at that commit.
    pub dirty: bool,
    /// The machine the run was made on.
    pub machine: Machine,
    /// The physics settings of the run, or why there are none.
    pub physics: Physics,
    /// The seeds used.
    pub seeds: Vec<u64>,
    /// The measured values.
    pub values: Vec<Measure>,
}

/// One of the result questions of the umbrella spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Question {
    /// Result question 1.
    R1,
    /// Result question 2.
    R2,
    /// Result question 3.
    R3,
    /// Result question 4.
    R4,
}

/// The machine a run was made on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Machine {
    /// The operating system, such as `windows`.
    pub os: String,
    /// The processor architecture, such as `x86_64`.
    pub arch: String,
    /// The processor's name.
    pub cpu: String,
    /// The number of cores.
    pub cores: u32,
}

/// The physics a run used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Physics {
    /// A Rapier world with these settings took part.
    #[serde(rename = "rapier")]
    Rapier(PhysicsSettings),
    /// No Rapier world took part, such as when the bridge is benched with a stand-in environment.
    #[serde(rename = "not_used")]
    NotUsed {
        /// Why no Rapier world was used.
        reason: String,
    },
}

/// One measured value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    /// What was measured.
    pub name: String,
    /// The measured number.
    pub value: f64,
    /// Its unit, as free text.
    pub unit: String,
    /// The point of a sweep the value belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditions: Option<Conditions>,
}

impl Format for Results {
    const NAME: &'static str = "results";
    const VERSION: u32 = 1;
    const TYPE_NAME: &'static str = "Results";
}

/// Reads a results file from JSON text and validates it.
///
/// # Errors
/// A [`FormatError`] for a parse error, a wrong format or version, or a broken rule.
pub fn load(text: &str) -> Result<Results, FormatError> {
    let results = text::load_json::<Results>(text)?;
    validate(&results)?;
    Ok(results)
}

/// Validates results and writes them as indented JSON.
///
/// # Errors
/// A [`FormatError`] when the results are not valid.
pub fn save(results: &Results) -> Result<String, FormatError> {
    validate(results)?;
    text::save_json(results, JsonStyle::Pretty)
}
