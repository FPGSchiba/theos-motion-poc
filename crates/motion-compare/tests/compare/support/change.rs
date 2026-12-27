//! Reading the synthetic results as inputs, and changing one value of them for a test.

use std::collections::BTreeMap;

use motion_compare::{CompareError, Inputs, Sides, Source};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::{Measure, Results};

use super::results::{Files, text};

/// The text conditions that name a value in a test.
pub type Point<'a> = &'a [(&'a str, &'a str)];

/// The points that are judged.
pub const STARTS: Point<'_> = &[("scene", "walk-punch-starts")];
pub const PUNCHES: Point<'_> = &[("scene", "walk-punch-starts"), ("part", "right_hand")];
pub const BUMPS: Point<'_> = &[("controller", "policy"), ("scenes", "bumps")];
pub const WALKS: Point<'_> = &[("controller", "policy"), ("scenes", "walks")];
pub const SHOVES: Point<'_> = &[("controller", "policy"), ("scenes", "shoves")];
pub const GENERATED: Point<'_> = &[("controller", "policy"), ("scenes", "generated-shoves")];

impl Files {
    /// The inputs these files make, or why they are refused.
    pub fn inputs(self) -> Result<Inputs, CompareError> {
        let sides = sides(self.r1, self.r3)?;
        let look = self.look.map(|results| source("look.json", results));
        Inputs::new(sides, source("r2.json", self.r2), look)
    }
}

/// The two sides that these results make, or why they are refused.
pub fn sides(r1: Results, r3: Results) -> Result<Sides, CompareError> {
    Sides::new(source("r1.json", r1), source("r3.json", r3))
}

/// Results as if read from `file`. The hash is made up.
pub fn source(file: &str, results: Results) -> Source {
    Source {
        file: file.to_owned(),
        sha256: "0".repeat(64),
        results,
    }
}

/// Sets the value `name` at `point`.
pub fn set(results: &mut Results, name: &str, point: Point<'_>, value: f64) {
    find(results, name, point).value = value;
}

/// Removes the value `name` at `point`.
pub fn remove(results: &mut Results, name: &str, point: Point<'_>) {
    let gone = find(results, name, point).clone();
    results.values.retain(|measure| *measure != gone);
}

/// Adds the value `name` at `point` once more, with one condition besides, so that the file stays
/// valid.
pub fn double(results: &mut Results, name: &str, point: Point<'_>) {
    let mut again = find(results, name, point).clone();
    set_condition(&mut again, "again", text("yes"));
    results.values.push(again);
}

/// Sets one condition of a value.
pub fn set_condition(measure: &mut Measure, condition: &str, value: ConditionValue) {
    let mut map: BTreeMap<_, _> = measure
        .conditions
        .iter()
        .flatten()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    map.insert(condition.to_owned(), value);
    measure.conditions = Some(Conditions::new(map));
}

/// The only value `name` at `point`. A `scene` that the point does not name must be missing, which
/// tells the overall preference from those of the scenes.
pub fn find<'a>(results: &'a mut Results, name: &str, point: Point<'_>) -> &'a mut Measure {
    let names_scene = point.iter().any(|(condition, _)| *condition == "scene");
    let mut found: Vec<_> = results
        .values
        .iter_mut()
        .filter(|measure| {
            let conditions = measure.conditions.as_ref();
            let has = |condition: &str| conditions.and_then(|all| all.get(condition));
            measure.name == name
                && (names_scene || has("scene").is_none())
                && point
                    .iter()
                    .all(|(condition, value)| has(condition) == Some(&text(value)))
        })
        .collect();
    assert_eq!(found.len(), 1, "`{name}` at {point:?} in a synthetic file");
    found.remove(0)
}
