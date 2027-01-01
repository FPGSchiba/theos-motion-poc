//! The values of the learned runs and the files that the report is made of.

use motion_formats::results::Measure;

use super::{count, measure, text};
use crate::error::CompareError;
use crate::find::one;
use crate::inputs::{Inputs, Source};

const GENERATED_SHOVES: &[(&str, &str)] =
    &[("controller", "policy"), ("scenes", "generated-shoves")];

/// `falls` and `measured_time` of the generated shoves, which stand beside the rate; and the level
/// and the helper factor of the learned run, and of that of R4 when its file is given.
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
    let of_r3 = (r3, ("controller", "P10"));
    let of_r4 = inputs.r4().map(|r4| (r4, ("question", "R4")));
    for (source, (condition, run)) in [of_r3].into_iter().chain(of_r4) {
        for name in ["level", "helper_factor"] {
            let value = one(source, name, &[])?;
            let conditions = [(condition, text(run))];
            values.push(measure(name, value.value, &value.unit, conditions));
        }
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
        inputs.r4(),
    ];
    all.into_iter().flatten().map(file).collect()
}

fn file(source: &Source) -> Measure {
    let results = &source.results;
    let question = results
        .question
        .map_or_else(|| "none".to_owned(), |question| format!("{question:?}"));
    let count = count(results.values.len());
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
