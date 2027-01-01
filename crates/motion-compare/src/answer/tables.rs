//! The tables of the ten fixed scenes and of the files that the numbers come from.

use super::{markdown, numbers};
use crate::error::CompareError;
use crate::find::{Values, at_most_one, check_there, text_of, unknown_text};
use crate::recordings::{FIXED_SCENES, Side};

/// The values of a scene in the order of the columns, with their decimals.
const OF_SCENE: [(&str, usize); 6] = [
    ("falls", 0),
    ("measured_time", 1),
    ("helper_share", 1),
    ("helper_side_share", 1),
    ("joint_error", 1),
    ("foot_sliding", 0),
];

/// One row per scene. Only here may a value be missing: a scene without footsteps has no sliding.
pub(super) fn scenes(values: Values<'_>) -> Result<String, CompareError> {
    let rows = FIXED_SCENES
        .into_iter()
        .map(|scene| {
            let [falls, time, helper, side, error, sliding] =
                OF_SCENE.map(|(name, decimals)| both_sides(values, scene, name, decimals));
            Ok([
                scene.to_owned(),
                falls?,
                time?,
                helper?,
                side?,
                error?,
                sliding?,
            ])
        })
        .collect::<Result<Vec<_>, CompareError>>()?;
    Ok(markdown::table(
        [
            "Scene",
            "Falls",
            "Measured time (s)",
            "Helper share (%)",
            "Sideways help (%)",
            "Joint error (cm)",
            "Foot sliding (mm per step)",
        ],
        rows,
    ))
}

fn both_sides(
    values: Values<'_>,
    scene: &str,
    name: &str,
    decimals: usize,
) -> Result<String, CompareError> {
    let of = |side: Side| {
        let point = [("scene", scene), ("controller", side.name())];
        let found = at_most_one(values, name, &point)?;
        Ok::<_, CompareError>(found.map_or_else(
            || "–".to_owned(),
            |found| numbers::text(found.value, decimals, &[]),
        ))
    };
    Ok(format!("{} / {}", of(Side::P08)?, of(Side::P10)?))
}

/// One row per file.
pub(super) fn sources(values: Values<'_>) -> Result<String, CompareError> {
    const NAME: &str = "source_values";
    // A judgement of the scenes is a file of R3 too, so that question may have two.
    for question in ["R1", "R2", "R3"] {
        check_there(values, NAME, &[("question", question)])?;
    }
    if values.has_question("R4") {
        check_there(values, NAME, &[("question", "R4")])?;
    }
    let rows = values
        .named(NAME)
        .map(|source| {
            let text = |condition| text_of(values, source, condition).map(str::to_owned);
            let changes = match text_of(values, source, "dirty")? {
                "no" => "",
                "yes" => " with uncommitted changes",
                other => return Err(unknown_text(values, source, "dirty", other)),
            };
            Ok([
                text("file")?,
                text("question")?,
                text("command")?,
                format!("{}{changes}", text("commit")?),
            ])
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(markdown::table(
        ["File", "Question", "Command", "Commit"],
        rows,
    ))
}
