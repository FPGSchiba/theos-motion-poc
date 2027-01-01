//! The values of a recording, measured again and compared with those of the results.

use motion_formats::conditions::Conditions;
use motion_formats::results::Measure;
use motion_metrics::{Input, StrikeMode, Totals, first_broken};

use super::Recording;
use crate::error::CompareError;
use crate::find;
use crate::inputs::Source;

/// The values that are measured again. They need no clips.
const MEASURED_AGAIN: [&str; 3] = ["falls", "helper_share", "foot_sliding"];

/// How far a value may be from the one in the results, relative to the larger of the two.
const TOLERANCE: f64 = 1e-9;

/// The values measured from the recording are those of the results at `point`. A value may be
/// missing, such as the sliding of a scene without a footstep, but then in both.
pub(super) fn check(
    source: &Source,
    point: &[(&str, &str)],
    recording: &Recording,
) -> Result<(), CompareError> {
    let measured = measure(recording)?;
    for name in MEASURED_AGAIN {
        let found = measured.iter().find(|m| m.name == name).map(|m| m.value);
        let listed = find::at_most_one(source, name, point)?.map(|m| m.value);
        let equal = match (found, listed) {
            (Some(found), Some(listed)) => nearly_equal(found, listed),
            (None, None) => true,
            _ => false,
        };
        if !equal {
            return Err(CompareError::OtherValue {
                file: recording.file.clone(),
                value: find::describe(name, point),
                found,
                results_file: source.file.clone(),
                listed,
            });
        }
    }
    Ok(())
}

fn measure(recording: &Recording) -> Result<Vec<Measure>, CompareError> {
    if let Some(at) = first_broken(&recording.episode) {
        return Err(CompareError::BrokenRecording {
            file: recording.file.clone(),
            at,
        });
    }
    let input = Input {
        episode: &recording.episode,
        strikes: StrikeMode::Skip,
        reference: None,
    };
    Totals::of(&input)
        .and_then(|totals| totals.measures(&Conditions::default()))
        .map_err(|error| CompareError::NotMeasured {
            file: recording.file.clone(),
            error,
        })
}

/// Two zeros are equal.
fn nearly_equal(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE * a.abs().max(b.abs())
}
