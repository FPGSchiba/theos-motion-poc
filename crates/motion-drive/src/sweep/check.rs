//! The rules of the plan file (§5.6 of the phase spec). Every broken rule is reported, with its
//! key.

use std::collections::HashSet;

use super::plan::{Grid, Plan, PunchPlan, VERSION};

/// Every rule `plan` breaks.
pub(super) fn plan(plan: &Plan) -> Vec<String> {
    let mut problems = Vec::new();
    if plan.version != VERSION {
        problems.push(format!(
            "`version`: must be {VERSION}, found {}",
            plan.version
        ));
    }
    if plan.grid_scenes.is_empty() {
        problems.push("`grid_scenes`: must hold at least one scene".to_owned());
    }
    scenes(plan, &mut problems);
    punch(&plan.punch, &mut problems);
    grid(&plan.grid, &mut problems);
    problems
}

fn scenes(plan: &Plan, problems: &mut Vec<String>) {
    let mut seen = HashSet::new();
    let all = plan
        .grid_scenes
        .iter()
        .enumerate()
        .map(|(i, s)| (format!("grid_scenes[{i}]"), s))
        .chain(
            plan.other_scenes
                .iter()
                .enumerate()
                .map(|(i, s)| (format!("other_scenes[{i}]"), s)),
        )
        .chain(std::iter::once((
            "punch.scene".to_owned(),
            &plan.punch.scene,
        )));
    for (key, path) in all {
        if let Some(reason) = path_problem(path) {
            problems.push(format!("`{key}`: {reason}"));
        } else if !seen.insert(path.as_str()) {
            problems.push(format!("`{key}`: the scene `{path}` is listed twice"));
        }
    }
}

/// Why `path` is not a plain relative path written with `/`, as in `docs/contracts/scene.md`.
fn path_problem(path: &str) -> Option<&'static str> {
    let bytes = path.as_bytes();
    if path.is_empty() {
        Some("is empty")
    } else if path.contains('\\') {
        Some("uses `\\`; write paths with `/`")
    } else if path.starts_with('/')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
    {
        Some("is absolute; write it relative to the repo root")
    } else if path.split('/').any(|part| part == "..") {
        Some("leaves the repo with `..`")
    } else {
        None
    }
}

fn punch(punch: &PunchPlan, problems: &mut Vec<String>) {
    if punch.part.is_empty() {
        problems.push("`punch.part`: is empty".to_owned());
    }
    if punch.starts == 0 {
        problems.push("`punch.starts`: must be at least 1".to_owned());
    }
    if u64::from(punch.first_start) + u64::from(punch.starts) > u64::from(u32::MAX) {
        problems.push(
            "`punch.first_start`: first_start + starts must not be more than 4294967295".to_owned(),
        );
    }
}

fn grid(grid: &Grid, problems: &mut Vec<String>) {
    let lists = [
        ("hip_height", &grid.hip_height),
        ("stiffness", &grid.stiffness),
        ("max_up_force", &grid.max_up_force),
        ("max_side_force", &grid.max_side_force),
        ("max_upright_torque", &grid.max_upright_torque),
    ];
    for (name, values) in lists {
        values_of(name, values, problems);
    }
    let ratio = grid.damping_per_stiffness;
    if let Some(reason) = value_problem(ratio) {
        problems.push(format!("`grid.damping_per_stiffness`: {reason}"));
    } else {
        for (i, &stiffness) in grid.stiffness.iter().enumerate() {
            if value_problem(stiffness).is_none() && value_problem(stiffness * ratio).is_some() {
                problems.push(format!(
                    "`grid.stiffness[{i}]`: its damping, stiffness times damping_per_stiffness, \
                     is too big for a scene file"
                ));
            }
        }
    }
}

fn values_of(name: &str, values: &[f64], problems: &mut Vec<String>) {
    if values.is_empty() {
        problems.push(format!("`grid.{name}`: must hold at least one value"));
    }
    for (i, &value) in values.iter().enumerate() {
        if let Some(reason) = value_problem(value) {
            problems.push(format!("`grid.{name}[{i}]`: {reason}"));
        } else if values[..i].contains(&value) {
            problems.push(format!(
                "`grid.{name}[{i}]`: the value {value} is listed twice"
            ));
        }
    }
}

/// Why a grid value cannot be used: it is negative, not finite, or too big for the `f32` of a
/// scene.
fn value_problem(value: f64) -> Option<&'static str> {
    if !value.is_finite() {
        Some("must be finite")
    } else if value < 0.0 {
        Some("must not be negative")
    } else if value > f64::from(f32::MAX) {
        Some("is too big for a scene file")
    } else {
        None
    }
}
