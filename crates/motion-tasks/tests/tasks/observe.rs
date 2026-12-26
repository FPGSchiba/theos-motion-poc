//! The body terms: gravity, pelvis frame, height and joint velocities.

use motion_formats::body::{self, Body};
use motion_formats::episode::{PartState, Target};
use motion_formats::scene::{self, Scene};
use motion_sim::world::empty_step;
use motion_sim::{Controls, World, settings};
use motion_tasks::observe::BodyFrame;
use motion_tasks::standing::layout;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");
const SCENE: &str = r#"(
    format: "scene",
    version: 2,
    name: "standing-probe",
    body: "bodies/human.body.ron",
    ground: Flat(friction: 0.8),
    start: (position: (0.0, 0.0), yaw: 0.0, pose: Rest),
    seed: 0,
    steps: 60,
)"#;
const TOLERANCE: f32 = 1e-5;
const AMPLITUDE: f32 = 0.05;

fn human() -> Body {
    body::load(HUMAN).expect("the human body loads")
}

fn scene() -> Scene {
    scene::load(SCENE).expect("the scene loads")
}

fn state(position: [f32; 3], rotation: [f32; 4], velocity: [f32; 3]) -> PartState {
    PartState {
        position,
        rotation,
        velocity,
        angular_velocity: [0.0; 3],
    }
}

/// Rest states of every part, except the pelvis, which is `pelvis`.
fn parts_with(body: &Body, pelvis: PartState) -> Vec<PartState> {
    let rest = state([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0; 3]);
    let mut parts = vec![rest; body.parts.len()];
    parts[body.pelvis().expect("a pelvis")] = pelvis;
    parts
}

fn about(axis: usize, angle: f32) -> [f32; 4] {
    let mut q = [0.0, 0.0, 0.0, (angle / 2.0).cos()];
    q[axis] = (angle / 2.0).sin();
    q
}

fn near(a: &[f32], b: &[f32]) {
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() < TOLERANCE, "{a:?} is not {b:?}");
    }
}

// AC: MP-09.1
#[test]
fn a_pelvis_tilted_a_quarter_turn_sees_gravity_along_its_x_axis() {
    let body = human();
    let frame = BodyFrame::new(&body).expect("a frame");
    let tilt = about(2, std::f32::consts::FRAC_PI_2);
    let pelvis = state([0.0, 0.93, 0.0], tilt, [0.0; 3]);
    let mut out = [9.0_f32; 3];
    frame.gravity(&parts_with(&body, pelvis), &mut out);
    near(&out, &[-1.0, 0.0, 0.0]);
}

// AC: MP-09.1
#[test]
fn a_turned_pelvis_sees_velocity_and_angular_velocity_in_its_own_frame() {
    let body = human();
    let frame = BodyFrame::new(&body).expect("a frame");
    let yaw = about(1, std::f32::consts::FRAC_PI_2);
    let mut pelvis = state([0.0, 0.93, 0.0], yaw, [1.0, 0.0, 0.0]);
    pelvis.angular_velocity = [0.0, 2.0, 0.0];
    let parts = parts_with(&body, pelvis);
    let mut out = [9.0_f32; 3];
    frame.pelvis_velocity(&parts, &mut out);
    near(&out, &[0.0, 0.0, 1.0]);
    frame.pelvis_angular_velocity(&parts, &mut out);
    near(&out, &[0.0, 2.0, 0.0]);
}

// AC: MP-09.1
#[test]
fn the_height_is_the_pelvis_y() {
    let body = human();
    let frame = BodyFrame::new(&body).expect("a frame");
    let pelvis = state([0.3, 0.93, -0.2], [0.0, 0.0, 0.0, 1.0], [0.0; 3]);
    let height = frame.pelvis_height(&parts_with(&body, pelvis));
    assert!((height - 0.93).abs() < TOLERANCE);
}

// AC: MP-09.1
#[test]
fn a_parent_and_child_turning_together_have_no_joint_velocity() {
    let body = human();
    let frame = BodyFrame::new(&body).expect("a frame");
    let mut parts = parts_with(&body, state([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0; 3]));
    for part in &mut parts {
        part.angular_velocity = [1.0, -2.0, 3.0];
    }
    let mut out = vec![9.0_f32; body.axis_count()];
    frame.joint_velocities(&parts, &mut out);
    assert!(out.iter().all(|v| v.abs() < TOLERANCE), "{out:?}");
}

fn observed(frame: &BodyFrame, parts: &[PartState], axes: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut angles, mut velocities) = (vec![0.0; axes], vec![0.0; axes]);
    frame.joint_angles(parts, &mut angles);
    frame.joint_velocities(parts, &mut velocities);
    (angles, velocities)
}

// AC: MP-09.1
#[test]
fn a_turned_parent_gives_the_velocity_in_its_own_frame_not_the_worlds() {
    let body = human();
    let frame = BodyFrame::new(&body).expect("a frame");
    let rest = state([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0; 3]);
    let mut parts = vec![rest; body.parts.len()];
    let pelvis = body.pelvis().expect("a pelvis");
    parts[pelvis].rotation = about(1, std::f32::consts::FRAC_PI_2);
    let chest = body.part_index("chest").expect("a chest");
    parts[chest].angular_velocity = [1.0, 0.0, 0.0];
    let mut out = vec![0.0_f32; body.axis_count()];
    frame.joint_velocities(&parts, &mut out);
    // The spine is the first joint (axes x, y, z). A quarter turn about y takes x to -z, so
    // world x is +z in the parent's frame; the world answer would be [1, 0, 0].
    near(&out[..3], &[0.0, 0.0, 1.0]);
}

// AC: MP-09.1
#[test]
fn a_joint_frame_turns_the_axes_the_velocity_is_read_along() {
    let mut body = human();
    let elbow = body
        .joints
        .iter_mut()
        .find(|j| j.name == "left_elbow")
        .expect("an elbow");
    elbow.frame = Some(about(2, std::f32::consts::FRAC_PI_2));
    let frame = BodyFrame::new(&body).expect("a frame");
    let rest = state([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0; 3]);
    let mut parts = vec![rest; body.parts.len()];
    let forearm = body.part_index("left_forearm").expect("a forearm");
    parts[forearm].angular_velocity = [1.0, 0.0, 0.0];
    let mut out = vec![0.0_f32; body.axis_count()];
    frame.joint_velocities(&parts, &mut out);
    // The elbow is the tenth axis (spine, neck, shoulder have nine) and turns about y of its frame.
    // A quarter turn about z takes y to -x, so the frame's y is world -x: world x is -1 along it.
    // Without the frame the answer would be 0.
    assert!((out[9] + 1.0).abs() < TOLERANCE, "{}", out[9]);
}

// AC: MP-09.1
#[test]
fn a_body_without_a_pelvis_or_with_an_unknown_part_is_refused_by_name() {
    let mut headless = human();
    for part in &mut headless.parts {
        part.roles = None;
    }
    let error = BodyFrame::new(&headless)
        .expect_err("no pelvis")
        .to_string();
    assert!(error.contains("pelvis"), "{error}");

    let mut broken = human();
    broken.joints[0].child = "nowhere".to_owned();
    let error = BodyFrame::new(&broken)
        .expect_err("unknown part")
        .to_string();
    assert!(
        error.contains("nowhere") && error.contains("spine"),
        "{error}"
    );
}

/// Steps at the start, in which the feet settle out of the ground: Rapier's velocity of a part
/// pressed into the ground is not the change of its pose there.
const SETTLING: usize = 3;

// AC: MP-09.1
// Rapier moves a part by the velocities of its sub-steps, so the angle of step n minus that of
// step n - 1, over dt, is the mean of the velocities at the ends of the two steps, not the velocity
// at the end of step n. The central difference of the brief differs from that by up to half the
// change of velocity per step, far above 0.05 rad/s right after the targets are set. The angle of
// a joint with several axes is a quaternion component, which follows the angular velocity only for
// small angles: the targets are small for that reason. The tolerance is the brief's.
#[test]
fn joint_velocities_match_the_finite_difference_of_the_angles() {
    let body = human();
    let frame = BodyFrame::new(&body).expect("a frame");
    let axes = body.axis_count();
    // No gravity: the doll hangs in the air, so no contact moves a part without a velocity.
    let mut physics = settings::standard();
    physics.gravity = [0.0; 3];
    let dt = physics.dt();
    let mut world = World::new(&body, &scene(), &physics, None).expect("a world");
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    // Random targets, drawn once, inside the layout's range and the amplitude.
    let range = layout::layout(&body);
    let (low, high) = (&range.actions[0].low, &range.actions[0].high);
    let mut controls = Controls::rest(&body);
    for (i, target) in controls.targets.iter_mut().enumerate() {
        *target = Target {
            angle: rng.random_range(low[i].max(-AMPLITUDE)..high[i].min(AMPLITUDE)),
            velocity: 0.0,
        };
    }
    let mut step = empty_step();
    let mut seen = Vec::new();
    for _ in 0..30 {
        world.step(&controls, &mut step).expect("a step");
        seen.push(observed(&frame, &step.parts, axes));
    }
    let mut worst = 0.0_f32;
    for n in SETTLING..seen.len() {
        for axis in 0..axes {
            let difference = (seen[n].0[axis] - seen[n - 1].0[axis]) / dt;
            let mean = f32::midpoint(seen[n].1[axis], seen[n - 1].1[axis]);
            worst = worst.max((mean - difference).abs());
        }
    }
    assert!(worst < 0.05, "the worst axis is off by {worst} rad/s");
}
