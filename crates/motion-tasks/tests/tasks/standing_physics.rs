//! The shoves of the standing task in the world: each changes the body's horizontal momentum by
//! `M·Δv` (spec §5.2). The world is driven directly, since the settings refuse friction 0.

use motion_drive::Shoves;
use motion_formats::body::{self, Body};
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::PartState;
use motion_formats::ground::Ground;
use motion_formats::scene::{Pose, Scene, Start};
use motion_sim::world::empty_step;
use motion_sim::{Controls, World, settings};
use motion_tasks::Range;
use motion_tasks::randomise::{self, BodyRanges, total_mass};
use motion_tasks::shoves::{self, SHOVE_STEPS, ShoveRanges};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");
const STEPS: u32 = 600;
const SPEED: f64 = 1.0;

fn human() -> Body {
    body::load(HUMAN).expect("the human body loads")
}

/// The horizontal momentum `Σ mᵢ vᵢ` (x and z), in kg·m/s.
fn momentum(body: &Body, parts: &[PartState]) -> [f64; 2] {
    body.parts
        .iter()
        .zip(parts)
        .fold([0.0; 2], |sum, (part, state)| {
            let mass = f64::from(part.mass);
            [
                sum[0] + mass * f64::from(state.velocity[0]),
                sum[1] + mass * f64::from(state.velocity[2]),
            ]
        })
}

fn scene(shoves: Vec<motion_formats::scene::Shove>) -> Scene {
    Scene {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "standing-momentum".to_owned(),
        body: "bodies/human.body.ron".to_owned(),
        ground: Ground::Flat { friction: 0.0 },
        start: Start {
            position: [0.0, 0.0],
            yaw: 0.0,
            pose: Pose::Rest,
        },
        clips: None,
        shoves: Some(shoves),
        helper: None,
        seed: 0,
        steps: STEPS,
    }
}

// AC: MP-09.1
#[test]
fn every_shove_changes_the_horizontal_momentum_by_mass_times_speed() {
    let mut rng = ChaCha8Rng::seed_from_u64(11);
    let ranges = BodyRanges {
        friction: Range::new(0.0, 0.0),
        mass_scale: Range::new(0.85, 1.15),
        motor_scale: Range::new(0.85, 1.15),
    };
    let body = randomise::body(&human(), &ranges, &mut rng)
        .expect("a body")
        .body;
    let shove_ranges = ShoveRanges {
        speed: Range::new(SPEED, SPEED),
        interval: Range::new(3.0, 3.0),
    };
    let physics = settings::standard();
    let step_seconds = 1.0 / f64::from(physics.steps_per_second);
    let schedule = shoves::schedule(&shove_ranges, &body, STEPS, step_seconds, &mut rng);
    assert_eq!(schedule.len(), 3);
    let scene = scene(schedule.clone());
    let pushes = Shoves::new(&scene, &body).expect("the shoves");
    let mut world = World::new(&body, &scene, &physics, None).expect("a world");
    let mut controls = Controls::rest(&body);
    let mut step = empty_step();
    let mut history = vec![momentum(&body, world.start())];
    for index in 0..STEPS {
        controls.pushes.clear();
        controls.pushes.extend(pushes.in_step(index));
        world.step(&controls, &mut step).expect("a step");
        history.push(momentum(&body, &step.parts));
    }
    let change = SPEED * total_mass(&body);
    for shove in &schedule {
        // history[n] is the momentum after n steps; the shove acts in steps start..start+6.
        let before = history[shove.start_step as usize];
        let after = history[(shove.start_step + SHOVE_STEPS) as usize];
        let direction = [f64::from(shove.force[0]), f64::from(shove.force[2])];
        let norm = direction[0].hypot(direction[1]);
        let delta = [after[0] - before[0], after[1] - before[1]];
        let want = [change * direction[0] / norm, change * direction[1] / norm];
        let error = (delta[0] - want[0]).hypot(delta[1] - want[1]);
        assert!(
            error <= 0.05 * change,
            "shove at step {}: change {delta:?}, wanted {want:?}",
            shove.start_step
        );
    }
}
