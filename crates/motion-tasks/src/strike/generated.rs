//! The 100 strikes that judge R4 (P12 spec, §5.8, item 2).
//!
//! Their number, their seed and what they are drawn from are constants and no options, so nobody can pick
//! lucky ones, and they do not change after the first full run. Nothing is tuned on them.

use motion_drive::Stage;
use motion_env::episode_seed;
use motion_formats::scene;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::files::{FRAMES_PER_SECOND, Files};
use super::scene::{Clips, Plan};
use super::schedule::{AFTER_STEPS, Draws, Planned};
use super::settings::{BOX, NOTICE, PAUSE, Settings};
use crate::TaskError;
use crate::config::refuse;

/// How many strikes [`generated`] gives.
pub const GENERATED: u32 = 100;
/// The seed they are drawn from.
pub const GENERATED_SEED: u64 = 12000;

/// The friction of their ground.
const FRICTION: f32 = 0.8;

/// What they are drawn from, whatever the settings of a run say.
const DRAWS: Draws = Draws {
    pause: PAUSE,
    notice: NOTICE,
    r#box: BOX,
};

/// An episode with one strike.
#[derive(Clone, Debug)]
pub struct Generated {
    /// The plain body on flat ground, without a helper. The episode ends 30 steps after the due step.
    pub stage: Stage,
    /// The strike.
    pub planned: Planned,
}

/// `strike-001` … `-100`, with the clips, the body, the part and the two frames of a run; nothing else of
/// `settings` has a say. The number in the name of a scene is also the episode its seed is made from. Draws,
/// from one generator per strike: the time in the walk, the step of the notice, the notice, the offset of
/// the target.
///
/// # Errors
/// [`TaskError::Settings`] naming `steps_per_second` when a step is not as long as a frame of the
/// settings, and the key of a part or a clip that cannot be used; [`TaskError::Format`] for a scene that
/// breaks a rule of the format.
pub fn generated(
    settings: &Settings,
    files: &Files,
    steps_per_second: u32,
) -> Result<Vec<Generated>, TaskError> {
    if steps_per_second != FRAMES_PER_SECOND {
        return Err(refuse(
            "steps_per_second",
            format!("{steps_per_second} is not {FRAMES_PER_SECOND}, the frames in a second"),
        ));
    }
    files.check(&settings.strike)?;
    let step_seconds = 1.0 / f64::from(steps_per_second);
    (1..=GENERATED)
        .map(|number| one(settings, files, step_seconds, number))
        .collect()
}

fn one(
    settings: &Settings,
    files: &Files,
    step_seconds: f64,
    number: u32,
) -> Result<Generated, TaskError> {
    let clips = Clips {
        settings,
        walk: &files.walk,
        punch: &files.punch,
    };
    let seed = episode_seed(GENERATED_SEED, 0, u64::from(number));
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let from = clips.draw_from(&mut rng);
    let planned = DRAWS.strike(0, &mut rng);
    let plan = Plan {
        name: format!("strike-{number:03}"),
        friction: FRICTION,
        from,
        strikes: &[planned],
        helper: None,
        seed,
        steps: planned.due + 1 + AFTER_STEPS,
    };
    let stage = clips.stage(files.body.clone(), plan, step_seconds);
    scene::validate(&stage.scene)?;
    scene::check_with_body(&stage.scene, &stage.body)?;
    Ok(Generated { stage, planned })
}
