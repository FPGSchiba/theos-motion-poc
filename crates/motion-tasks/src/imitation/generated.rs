//! The generated scenes of R3 (spec §5.8, item 3): enough walking under shoves for "at most one fall
//! in ten minutes" to mean something.
//!
//! Their number and seed are constants and no options, so nobody can pick lucky ones, and they do
//! not change after the first full run.

use motion_env::episode_seed;
use motion_formats::body::Body;
use motion_formats::ground::Ground;
use motion_formats::scene::{self, Scene};
use motion_formats::{FormatError, Problem};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::TaskError;
use crate::limits::LIMITS;
use crate::shoves::{ShoveRanges, schedule};

/// How many scenes [`generated`] gives.
pub const GENERATED: u32 = 40;
/// The seed they are drawn from.
pub const GENERATED_SEED: u64 = 9100;

fn refuse(path: &str, message: &str) -> TaskError {
    TaskError::Format(FormatError::Invalid(vec![Problem {
        path: path.to_owned(),
        message: message.to_owned(),
    }]))
}

/// `generated-shoves-01` … `-40`: `base` with a ground seed and a shove schedule of its own, the
/// shoves for the mass of `body` and from the ranges of MP-09.1. The number in the name of a scene
/// is also the episode its seed is made from; the ground's seed is drawn first, then the shoves.
///
/// # Errors
/// [`TaskError::Format`] for a `base` without bumps, whose ground has no seed, for 0 steps per
/// second, and for a scene that breaks a rule of the format or does not fit `body`.
pub fn generated(
    base: &Scene,
    body: &Body,
    steps_per_second: u32,
) -> Result<Vec<Scene>, TaskError> {
    if steps_per_second == 0 {
        return Err(refuse("steps_per_second", "must be above 0"));
    }
    let step_seconds = 1.0 / f64::from(steps_per_second);
    (1..=GENERATED)
        .map(|number| one(base, body, step_seconds, number))
        .collect()
}

fn one(base: &Scene, body: &Body, step_seconds: f64, number: u32) -> Result<Scene, TaskError> {
    let mut scene = base.clone();
    scene.name = format!("generated-shoves-{number:02}");
    scene.seed = episode_seed(GENERATED_SEED, 0, u64::from(number));
    let mut rng = ChaCha8Rng::seed_from_u64(scene.seed);
    let Ground::Bumpy { seed, .. } = &mut scene.ground else {
        return Err(refuse(
            "ground",
            "must be Bumpy: a generated scene has a ground seed of its own",
        ));
    };
    *seed = rng.random();
    let ranges = ShoveRanges {
        speed: LIMITS.shove_speed,
        interval: LIMITS.shove_interval,
    };
    let shoves = schedule(&ranges, body, scene.steps, step_seconds, &mut rng);
    scene.shoves = (!shoves.is_empty()).then_some(shoves);
    scene::validate(&scene)?;
    scene::check_with_body(&scene, body)?;
    Ok(scene)
}
