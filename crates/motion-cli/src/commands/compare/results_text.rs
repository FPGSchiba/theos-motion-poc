//! The text of the results files that the comparison writes.

use anyhow::Context;
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Measure, Physics, Question, Results};
use motion_formats::{FormatName, FormatVersion};
use motion_provenance::Provenance;

/// The text of a results file with these values, made by this run.
///
/// # Errors
/// Values that break a rule of the format.
pub fn results_text(
    question: Option<Question>,
    provenance: Provenance,
    physics: PhysicsSettings,
    seeds: Vec<u64>,
    values: Vec<Measure>,
) -> anyhow::Result<String> {
    let results = Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question,
        command: provenance.command,
        commit: provenance.commit,
        dirty: provenance.dirty,
        machine: provenance.machine,
        physics: Physics::Rapier(physics),
        seeds,
        values,
    };
    results::save(&results).context("the results are not valid")
}
