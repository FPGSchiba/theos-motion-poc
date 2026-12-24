//! The stored pendulum policy, played with `tract`, against what `PyTorch` answered.

mod common;

use std::fs;
use std::path::Path;

use common::{Checkpoint, TestResult, physics};
use motion_policy::{Policy, World};
use serde_json::Value;

const LIMIT: f32 = 1e-4;

type Matrix = Vec<Vec<f32>>;

fn reference() -> Result<(Matrix, Matrix), Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pendulum/reference.json");
    let json: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    Ok((
        serde_json::from_value(json["observations"].clone())?,
        serde_json::from_value(json["actions"].clone())?,
    ))
}

fn load(checkpoint: &Checkpoint) -> Result<Policy, Box<dyn std::error::Error>> {
    Ok(Policy::load(
        checkpoint.path(),
        &checkpoint.layout()?,
        World::NoRapier,
    )?)
}

fn largest_difference(got: &[f32], expected: &[Vec<f32>]) -> f32 {
    got.iter()
        .zip(expected.iter().flatten())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

// AC: MP-06.3
#[test]
fn tract_matches_pytorch_on_the_stored_inputs() -> TestResult {
    let (observations, actions) = reference()?;
    assert_eq!(observations.len(), 100);
    let policy = load(&Checkpoint::new()?)?;

    let flat: Vec<f32> = observations.iter().flatten().copied().collect();
    let batch = policy.act(&flat)?;
    assert_eq!(batch.len(), 100);
    assert!(largest_difference(&batch, &actions) < LIMIT);

    let mut single = Vec::new();
    for row in &observations {
        single.extend(policy.act(row)?);
    }
    assert_eq!(single.len(), 100);
    assert!(largest_difference(&single, &actions) < LIMIT);

    let seven: Vec<f32> = observations[..7].iter().flatten().copied().collect();
    let part = policy.act(&seven)?;
    assert_eq!(part.len(), 7);
    assert!(largest_difference(&part, &actions[..7]) < LIMIT);
    Ok(())
}

#[test]
fn actions_stay_between_minus_one_and_one() -> TestResult {
    let (observations, _) = reference()?;
    let flat: Vec<f32> = observations.iter().flatten().copied().collect();
    let policy = load(&Checkpoint::new()?)?;
    assert!(policy.act(&flat)?.iter().all(|a| (-1.0..=1.0).contains(a)));
    Ok(())
}

#[test]
fn an_empty_slice_gives_no_actions() -> TestResult {
    assert_eq!(load(&Checkpoint::new()?)?.act(&[])?, Vec::<f32>::new());
    Ok(())
}

#[test]
fn equal_physics_load() -> TestResult {
    let checkpoint = Checkpoint::new()?;
    checkpoint.write("physics.json", physics().to_json()?)?;
    let policy = Policy::load(
        checkpoint.path(),
        &checkpoint.layout()?,
        World::Rapier(&physics()),
    )?;
    assert_eq!(policy.layout(), &checkpoint.layout()?);
    Ok(())
}
