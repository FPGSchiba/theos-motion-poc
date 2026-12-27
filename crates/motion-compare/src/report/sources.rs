//! The values of the learned run and the files that the report is made of.

use motion_formats::results::Measure;

use super::{measure, text};
use crate::error::CompareError;
use crate::find::one;
use crate::inputs::{Inputs, Source};

const GENERATED_SHOVES: &[(&str, &str)] =
    &[("controller", "policy"), ("scenes", "generated-shoves")];

/// `falls` and `measured_time` of the generated shoves, which stand beside the rate; and the level
/// and the helper factor of the learned run.
pub(super) fn run(inputs: &Inputs) -> Result<Vec<Measure>, CompareError> {
    let r3 = inputs.sides().r3();
    let mut values = Vec::new();
    for name in ["falls", "measured_time"] {
        let value = one(r3, name, GENERATED_SHOVES)?;
        values.push(measure(
            name,
            value.value,
            &value.unit,
            [
                ("controller", text("P10")),
                ("scenes", text("generated-shoves")),
            ],
        ));
    }
    for name in ["level", "helper_factor"] {
        let value = one(r3, name, &[])?;
        let conditions = [("controller", text("P10"))];
        values.push(measure(name, value.value, &value.unit, conditions));
    }
    Ok(values)
}

/// One value per file, with how many values it has.
pub(super) fn files(inputs: &Inputs) -> Vec<Measure> {
    let sides = inputs.sides();
    let all = [
        Some(sides.r1()),
        Some(inputs.r2()),
        Some(sides.r3()),
        inputs.look(),
    ];
    all.into_iter().flatten().map(file).collect()
}

fn file(source: &Source) -> Measure {
    let results = &source.results;
    let question = results
        .question
        .map_or_else(|| "none".to_owned(), |question| format!("{question:?}"));
    let count = f64::from(u32::try_from(results.values.len()).unwrap_or(u32::MAX));
    measure(
        "source_values",
        count,
        "count",
        [
            ("file", text(&source.file)),
            ("question", text(&question)),
            ("command", text(&results.command)),
            ("commit", text(&results.commit)),
            ("dirty", text(if results.dirty { "yes" } else { "no" })),
            ("sha256", text(&source.sha256)),
        ],
    )
}
