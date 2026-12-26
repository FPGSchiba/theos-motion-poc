//! One episode of the standing task (spec §5.2): its body, scene and world, built from a seed, and
//! the judge that tells how a step ends it.

use motion_drive::Shoves;
use motion_formats::body::Body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::{PartState, Step};
use motion_formats::ground::Ground;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{Pose, Scene, Shove, Start};
use motion_metrics::{FallRule, is_broken};
use motion_sim::World;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::settings::Settings;
use crate::TaskError;
use crate::delay::Delay;
use crate::randomise::{self, BodyRanges};
use crate::shoves::{self, ShoveRanges};

/// The name of the scene of every episode.
pub const SCENE_NAME: &str = "standing";
/// A part further than this from the origin, in m, breaks the episode.
pub const MAX_DISTANCE: f64 = 100.0;

/// How an episode ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// It reached its length without a fall.
    Survived,
    /// The fall rule said the body fell.
    Fell,
    /// A state was not finite, or a part went further than [`MAX_DISTANCE`] from the origin.
    Broken,
}

/// What an episode was built from: the header of its recording.
#[derive(Clone, Debug, PartialEq)]
pub struct EpisodeInfo {
    /// The randomised body, as simulated.
    pub body: Body,
    /// The scene, with the shoves of the episode.
    pub scene: Scene,
    /// The control delay, in steps.
    pub delay_steps: u32,
}

/// An episode being played: what it was built from and the parts that play it.
pub(crate) struct Episode {
    pub(crate) info: EpisodeInfo,
    pub(crate) world: World,
    pub(crate) rule: FallRule,
    pub(crate) shoves: Shoves,
    pub(crate) delay: Delay,
}

/// The scene of an episode: flat ground with `friction`, start `Rest` at (0, 0) with yaw 0, no clips,
/// no helper.
fn scene(settings: &Settings, friction: f32, shoves: Vec<Shove>, seed: u64, steps: u32) -> Scene {
    Scene {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: SCENE_NAME.to_owned(),
        body: settings.body.clone(),
        ground: Ground::Flat { friction },
        start: Start {
            position: [0.0, 0.0],
            yaw: 0.0,
            pose: Pose::Rest,
        },
        clips: None,
        shoves: (!shoves.is_empty()).then_some(shoves),
        helper: None,
        seed,
        steps,
    }
}

/// Builds the episode of `seed`. Draws, from one generator: the body (friction, masses, motors),
/// the delay, then the shoves.
///
/// # Errors
/// [`TaskError`] when the drawn body or scene is not valid, or the world refuses them.
pub(crate) fn build(
    settings: &Settings,
    base: &Body,
    steps: u32,
    physics: &PhysicsSettings,
    seed: u64,
) -> Result<Episode, TaskError> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let ranges = BodyRanges {
        friction: settings.friction,
        mass_scale: settings.mass_scale,
        motor_scale: settings.motor_scale,
    };
    let drawn = randomise::body(base, &ranges, &mut rng)?;
    let delay_steps = settings.delay_steps.draw(&mut rng);
    let shove_ranges = ShoveRanges {
        speed: settings.shove_speed,
        interval: settings.shove_interval,
    };
    let step_seconds = 1.0 / f64::from(physics.steps_per_second);
    let schedule = shoves::schedule(&shove_ranges, &drawn.body, steps, step_seconds, &mut rng);
    let scene = scene(settings, drawn.friction, schedule, seed, steps);
    let world = World::new(&drawn.body, &scene, physics, None)?;
    let rule = FallRule::new(&drawn.body, &scene.ground)?;
    let shoves = Shoves::new(&scene, &drawn.body)?;
    let delay = Delay::new(delay_steps, drawn.body.axis_count());
    Ok(Episode {
        info: EpisodeInfo {
            body: drawn.body,
            scene,
            delay_steps,
        },
        world,
        rule,
        shoves,
        delay,
    })
}

/// Whether a part is further than [`MAX_DISTANCE`] from the origin.
fn is_far(part: &PartState) -> bool {
    let squared: f64 = part
        .position
        .iter()
        .map(|x| f64::from(*x) * f64::from(*x))
        .sum();
    squared > MAX_DISTANCE * MAX_DISTANCE
}

/// How `step` ends the episode, if it does: [`Ending::Broken`] (a number the metrics cannot read,
/// by `motion_metrics::is_broken`, or a part beyond [`MAX_DISTANCE`]) before [`Ending::Fell`];
/// `None` when it goes on. The time limit is not the judge's part.
#[must_use]
pub fn judge(step: &Step, rule: &FallRule) -> Option<Ending> {
    if is_broken(step) || step.parts.iter().any(is_far) {
        Some(Ending::Broken)
    } else if rule.is_fallen(step) {
        Some(Ending::Fell)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use motion_formats::body;
    use motion_formats::episode::{Contact, ContactOther};
    use motion_sim::doll::rest_states;
    use motion_sim::world::empty_step;

    use super::*;

    const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");

    fn rule_and_rest() -> (FallRule, Step, Body) {
        let body = body::load(HUMAN).expect("the human body loads");
        let rule = FallRule::new(&body, &Ground::Flat { friction: 0.8 }).expect("a rule");
        let mut step = empty_step();
        step.parts = rest_states(&body);
        (rule, step, body)
    }

    // AC: MP-09.1
    #[test]
    fn the_rest_pose_goes_on() {
        let (rule, step, _) = rule_and_rest();
        assert_eq!(judge(&step, &rule), None);
    }

    // AC: MP-09.1
    #[test]
    fn a_low_pelvis_or_a_chest_on_the_ground_is_a_fall() {
        let (rule, mut step, body) = rule_and_rest();
        let pelvis = body.pelvis().expect("a pelvis");
        let chest = body.part_index("chest").expect("a chest");
        let mut low = step.clone();
        low.parts[pelvis].position[1] = 0.1;
        assert_eq!(judge(&low, &rule), Some(Ending::Fell));
        step.contacts.push(Contact {
            part: u32::try_from(chest).expect("a small index"),
            other: ContactOther::Ground,
            point: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            impulse: 1.0,
        });
        assert_eq!(judge(&step, &rule), Some(Ending::Fell));
    }

    // AC: MP-09.1
    #[test]
    fn a_state_that_is_not_finite_is_broken() {
        let (rule, mut step, _) = rule_and_rest();
        step.parts[3].velocity[1] = f32::NAN;
        assert_eq!(judge(&step, &rule), Some(Ending::Broken));
        let (rule, mut step, _) = rule_and_rest();
        step.parts[0].position[0] = f32::INFINITY;
        assert_eq!(judge(&step, &rule), Some(Ending::Broken));
    }

    // AC: MP-09.1
    #[test]
    fn a_part_beyond_100_m_is_broken_also_when_it_fell() {
        let (rule, mut step, _) = rule_and_rest();
        step.parts[5].position = [80.0, 1.0, 61.0];
        assert_eq!(judge(&step, &rule), Some(Ending::Broken));
        step.parts[5].position = [70.0, 1.0, 70.0];
        assert_eq!(judge(&step, &rule), None, "99 m is not beyond 100 m");
        let pelvis = 0;
        step.parts[pelvis].position = [0.0, 0.05, 101.0];
        assert_eq!(judge(&step, &rule), Some(Ending::Broken));
    }
}
