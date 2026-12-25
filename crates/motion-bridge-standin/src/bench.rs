//! Writes the results file of the bench: steps per second of stand-ins by number of threads.

use std::collections::BTreeMap;
use std::path::Path;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::{self, Measure, Physics, Results};
use motion_formats::{FormatName, FormatVersion};
use pyo3::exceptions::{PyOSError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;

/// Why no Rapier world is in the results.
const NOT_USED: &str = "a stand-in environment was stepped, no Rapier world";

/// Builds the results, validates them and writes them to `out`, whose folder is made if needed.
///
/// Nothing is written when the results do not validate.
///
/// # Errors
/// `RuntimeError` when the provenance of `repo` cannot be collected, `ValueError` when the
/// results do not validate, `OSError` when the file cannot be written.
pub(crate) fn write_bench(
    out: &Path,
    args: &[String],
    repo: &Path,
    seed: u64,
    num_envs: usize,
    steps_per_second: &[(usize, f64)],
) -> PyResult<()> {
    let provenance = motion_provenance::collect(args, repo)
        .map_err(|error| PyRuntimeError::new_err(error.to_string()))?;
    let results = Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question: None,
        command: provenance.command,
        commit: provenance.commit,
        dirty: provenance.dirty,
        machine: provenance.machine,
        physics: Physics::NotUsed {
            reason: NOT_USED.to_owned(),
        },
        seeds: vec![seed],
        values: steps_per_second
            .iter()
            .map(|&(threads, value)| measure(threads, num_envs, value))
            .collect(),
    };
    let text = results::save(&results).map_err(|error| PyValueError::new_err(error.to_string()))?;
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder).map_err(|error| PyOSError::new_err(error.to_string()))?;
    }
    std::fs::write(out, text).map_err(|error| PyOSError::new_err(error.to_string()))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a count of threads or environments is exact"
)]
fn measure(threads: usize, num_envs: usize, value: f64) -> Measure {
    let number = |count: usize| ConditionValue::Number(count as f64);
    Measure {
        name: "steps_per_second".to_owned(),
        value,
        unit: "1/s".to_owned(),
        conditions: Some(Conditions::new(BTreeMap::from([
            ("threads".to_owned(), number(threads)),
            ("num_envs".to_owned(), number(num_envs)),
        ]))),
    }
}
