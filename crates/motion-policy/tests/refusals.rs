//! Everything `Policy::load` and `Policy::act` refuse.

mod common;

use std::fs;

use common::{Checkpoint, TestResult, physics};
use motion_formats::layout::{self, Layout};
use motion_policy::{Policy, PolicyError, World};

fn load_with(checkpoint: &Checkpoint, expected: &Layout, world: World<'_>) -> PolicyError {
    match Policy::load(checkpoint.path(), expected, world) {
        Ok(_) => PolicyError::Inference {
            message: "the checkpoint loaded".to_owned(),
        },
        Err(error) => error,
    }
}

fn refusal(checkpoint: &Checkpoint) -> Result<PolicyError, Box<dyn std::error::Error>> {
    Ok(load_with(
        checkpoint,
        &checkpoint.layout()?,
        World::NoRapier,
    ))
}

fn with_layout(
    checkpoint: &Checkpoint,
    change: impl Fn(&mut Layout),
) -> Result<Layout, Box<dyn std::error::Error>> {
    let mut layout = checkpoint.layout()?;
    change(&mut layout);
    Ok(layout)
}

fn bigger_observation(layout: &mut Layout) {
    layout.observations[1].size += 1;
    layout.observations[1].components.push("extra".to_owned());
}

fn bigger_action(layout: &mut Layout) {
    layout.actions[0].size += 1;
    layout.actions[0].components.push("extra".to_owned());
    layout.actions[0].low.push(-2.0);
    layout.actions[0].high.push(2.0);
}

#[test]
fn a_missing_layout_is_a_read_error() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    let expected = checkpoint.layout()?;
    fs::remove_file(checkpoint.path().join("layout.json"))?;
    let error = load_with(&checkpoint, &expected, World::NoRapier);
    assert!(matches!(error, PolicyError::Read { .. }), "{error:?}");
    Ok(())
}

#[test]
fn a_missing_network_is_a_read_error() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    fs::remove_file(checkpoint.path().join("policy.onnx"))?;
    let error = refusal(&checkpoint)?;
    assert!(matches!(error, PolicyError::Read { .. }), "{error:?}");
    Ok(())
}

#[test]
fn a_missing_physics_file_is_refused_when_a_world_is_given() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    let error = load_with(
        &checkpoint,
        &checkpoint.layout()?,
        World::Rapier(&physics()),
    );
    assert!(
        matches!(error, PolicyError::PhysicsMissing { .. }),
        "{error:?}"
    );
    Ok(())
}

#[test]
fn a_broken_layout_is_a_format_error() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    let expected = checkpoint.layout()?;
    checkpoint.write("layout.json", "{ not json")?;
    let error = load_with(&checkpoint, &expected, World::NoRapier);
    assert!(matches!(error, PolicyError::Format { .. }), "{error:?}");
    Ok(())
}

#[test]
fn a_layout_that_differs_in_one_high_is_refused() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    let expected = with_layout(&checkpoint, |l| l.actions[0].high[0] = 3.0)?;
    let error = load_with(&checkpoint, &expected, World::NoRapier);
    match error {
        PolicyError::LayoutDiffers { found, expected } => {
            assert_eq!(found, "pendulum v1");
            assert_eq!(expected, "pendulum v1");
        }
        other => return Err(format!("{other:?}").into()),
    }
    Ok(())
}

#[test]
fn physics_that_differ_name_exactly_the_key() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    let mut stored = physics();
    stored.solver_iterations = 4;
    checkpoint.write("physics.json", stored.to_json()?)?;
    let error = load_with(
        &checkpoint,
        &checkpoint.layout()?,
        World::Rapier(&physics()),
    );
    match error {
        PolicyError::PhysicsDiffers { keys } => assert_eq!(keys, ["solver_iterations"]),
        other => return Err(format!("{other:?}").into()),
    }
    Ok(())
}

#[test]
fn physics_are_refused_where_no_world_is_given() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    checkpoint.write("physics.json", physics().to_json()?)?;
    let error = refusal(&checkpoint)?;
    assert!(
        matches!(error, PolicyError::PhysicsUnexpected { .. }),
        "{error:?}"
    );
    Ok(())
}

#[test]
fn a_file_that_is_no_onnx_is_a_network_error() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    checkpoint.write("policy.onnx", "this is not a network")?;
    let error = refusal(&checkpoint)?;
    assert!(matches!(error, PolicyError::Network { .. }), "{error:?}");
    Ok(())
}

#[test]
fn one_more_observation_gives_a_network_size_error() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    let bigger = with_layout(&checkpoint, bigger_observation)?;
    checkpoint.write("layout.json", layout::save(&bigger)?)?;
    let error = load_with(&checkpoint, &bigger, World::NoRapier);
    assert!(
        matches!(
            error,
            PolicyError::NetworkSize {
                what: "observations",
                found: 3,
                expected: 4
            }
        ),
        "{error:?}"
    );
    Ok(())
}

#[test]
fn one_more_action_gives_a_network_size_error() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    let bigger = with_layout(&checkpoint, bigger_action)?;
    checkpoint.write("layout.json", layout::save(&bigger)?)?;
    let error = load_with(&checkpoint, &bigger, World::NoRapier);
    assert!(
        matches!(
            error,
            PolicyError::NetworkSize {
                what: "actions",
                found: 1,
                expected: 2
            }
        ),
        "{error:?}"
    );
    Ok(())
}

fn loaded() -> Result<Policy, Box<dyn std::error::Error>> {
    let checkpoint = Checkpoint::new()?;
    Ok(Policy::load(
        checkpoint.path(),
        &checkpoint.layout()?,
        World::NoRapier,
    )?)
}

#[test]
fn four_numbers_for_three_observations_are_refused() -> TestResult {
    let error = loaded()?.act(&[0.0; 4]).err();
    assert!(
        matches!(error, Some(PolicyError::Length { found: 4, size: 3 })),
        "{error:?}"
    );
    Ok(())
}

#[test]
fn numbers_that_are_not_finite_name_row_and_column() -> TestResult {
    let policy = loaded()?;
    for (bad, column) in [(f32::NAN, 2), (f32::INFINITY, 0), (f32::NEG_INFINITY, 1)] {
        let mut input = [0.5_f32; 6];
        input[3 + column] = bad;
        let error = policy.act(&input).err();
        assert!(
            matches!(
                error,
                Some(PolicyError::NotFinite {
                    what: "observation",
                    row: 1,
                    column: c
                }) if c == column
            ),
            "{error:?}"
        );
    }
    Ok(())
}
