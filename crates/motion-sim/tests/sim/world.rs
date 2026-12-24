//! One body in one scene: what a step does, reports and refuses.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use motion_formats::body::{Body, Shape};
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::{
    EndReason, EpisodeReader, EpisodeWriter, Header, HelperWrench, PartState, Step, Target,
};
use motion_formats::scene::{HelperSettings, Scene, Shove};
use motion_sim::doll::{PairFilter, rest_states};
use motion_sim::world::empty_step;
use motion_sim::{Controls, Push, SimError, World, ground, settings};
use rapier3d::prelude::Vector;

use crate::support::{
    BUMPY, FLAT, MASS, clip_scene, doll, human, insert, one_part, part_index, refused, run, scene,
    states, world,
};

const BALL: Shape = Shape::Ball { radius: 0.1 };

/// A world whose body starts in its rest pose, but 5 m higher, with or without gravity.
fn in_the_air(body: &Body, gravity: bool) -> World {
    let mut settings = settings::standard();
    if !gravity {
        settings.gravity = [0.0; 3];
    }
    let mut start = rest_states(body);
    for state in &mut start {
        state.position[1] += 5.0;
    }
    World::new(body, &clip_scene(), &settings, Some(&start)).expect("a valid body and start")
}

/// Steps the world with the controls and returns what it reports.
fn step(world: &mut World, controls: &Controls) -> Step {
    let mut out = empty_step();
    world.step(controls, &mut out).expect("a step");
    out
}

fn push(part: usize, force: [f32; 3]) -> Push {
    Push { part, force }
}

fn pushing(body: &Body, pushes: &[Push]) -> Controls {
    Controls {
        pushes: pushes.to_vec(),
        ..Controls::rest(body)
    }
}

/// The velocity of the centre of mass.
fn velocity(body: &Body, parts: &[PartState]) -> Vector {
    let total: f32 = body.parts.iter().map(|part| part.mass).sum();
    let moved = body.parts.iter().zip(parts);
    moved
        .map(|(part, state)| part.mass * Vector::from_array(state.velocity))
        .sum::<Vector>()
        / total
}

fn is_near(found: [f32; 3], wanted: [f32; 3], tolerance: f32) -> bool {
    (Vector::from_array(found) - Vector::from_array(wanted)).length() <= tolerance
}

#[test]
fn rest_controls_hold_the_rest_pose() {
    let body = human();
    let controls = Controls::rest(&body);
    assert_eq!(controls.targets.len(), body.axis_count());
    let still = |t: &Target| t.angle.abs() + t.velocity.abs() == 0.0;
    assert!(controls.targets.iter().all(still));
    assert_eq!(controls.helper.force, [0.0; 3]);
    assert_eq!(controls.helper.torque, [0.0; 3]);
    assert_eq!(controls.pushes, []);
}

// AC: MP-02.3
#[test]
fn a_step_reports_what_happened() {
    let body = doll();
    let mut world = world(&body, &scene(FLAT));
    assert_eq!(world.body(), &body);
    assert_eq!(world.settings(), &settings::standard());
    assert_eq!(world.steps_done(), 0);
    let mut controls = Controls::rest(&body);
    controls.targets[3] = Target {
        angle: 0.4,
        velocity: 0.1,
    };
    controls.helper = HelperWrench {
        force: [1.0, 20.0, 3.0],
        torque: [0.5, 0.0, -0.5],
    };
    // The same doll driven by hand in a bare Rapier world.
    let mut bare = settings::physics_world(&settings::standard()).expect("standard settings");
    ground::insert(&mut bare, &FLAT).expect("a valid ground");
    let mut filter = PairFilter::default();
    let by_hand = insert(&mut bare, &mut filter, &body, world.start());
    by_hand.set_targets(&mut bare, &controls.targets);
    let pelvis = &mut bare.bodies[by_hand.parts()[part_index(&body, "pelvis")]];
    pelvis.add_force(Vector::from_array(controls.helper.force), true);
    pelvis.add_torque(Vector::from_array(controls.helper.torque), true);

    let mut out = empty_step();
    for number in 0..3 {
        world.step(&controls, &mut out).expect("a step");
        run(&mut bare, &filter, 1);
        assert_eq!(out.step, number);
        assert_eq!(world.steps_done(), number + 1);
        assert_eq!(out.parts, states(&by_hand, &bare), "step {number}");
        assert_ne!(out.parts, world.start());
        assert_eq!(out.targets, controls.targets);
        assert_eq!(out.helper, controls.helper);
        assert_eq!(out.rewards, [0.0; 0]);
    }
}

/// A header with body, settings and start of the world.
fn header(world: &World, scene: &Scene) -> Header {
    Header {
        format: FormatName::default(),
        version: FormatVersion::default(),
        body: world.body().clone(),
        scene: scene.clone(),
        clips: Vec::new(),
        controller: "rest pose".to_owned(),
        conditions: None,
        physics: world.settings().clone(),
        commit: "0".repeat(40),
        rewards: Vec::new(),
        start: world.start().to_vec(),
    }
}

// AC: MP-02.3
#[test]
fn an_episode_of_the_world_is_accepted_by_the_contract() {
    let body = human();
    let mut scene = scene(BUMPY);
    scene.start.position = [0.5, -1.0];
    scene.start.yaw = 0.7;
    let mut world = world(&body, &scene);
    let header = header(&world, &scene);
    let mut writer = EpisodeWriter::new(Vec::new(), &header).expect("a valid header");
    let controls = Controls::rest(&body);
    let steps: Vec<Step> = (0..30).map(|_| step(&mut world, &controls)).collect();
    for step in &steps {
        writer.step(step).expect("a valid step");
    }
    let bytes = writer.finish(EndReason::Finished).expect("a whole episode");
    let touched = steps.iter().any(|step| !step.contacts.is_empty());
    assert!(touched, "the feet reach the ground");

    let mut reader = EpisodeReader::new(bytes.as_slice()).expect("a valid header");
    assert_eq!(reader.header(), &header);
    let read: Vec<Step> = reader.by_ref().collect::<Result<_, _>>().expect("steps");
    assert_eq!(read, steps);
    assert_eq!(reader.end().map(|end| end.steps), Some(30));
}

#[test]
fn a_push_lasts_one_step_and_acts_on_the_centre() {
    let body = one_part(BALL, 0.8);
    // Along every axis, so that a push beside the centre would turn the ball wherever it acts.
    let whole = [push(0, [60.0, -30.0, 45.0])];
    let split = [push(0, [40.0, 0.0, 45.0]), push(0, [20.0, -30.0, 0.0])];
    for pushes in [whole.as_slice(), split.as_slice()] {
        let mut world = in_the_air(&body, false);
        let pushed = step(&mut world, &pushing(&body, pushes)).parts[0];
        let wanted = Vector::from_array(whole[0].force) / 60.0 / MASS;
        let tolerance = 0.01 * wanted.length();
        assert!(
            is_near(pushed.velocity, wanted.to_array(), tolerance),
            "{pushed:?}"
        );
        assert!(
            is_near(pushed.angular_velocity, [0.0; 3], 1e-4),
            "{pushed:?}"
        );
        for _ in 0..10 {
            let later = step(&mut world, &Controls::rest(&body)).parts[0];
            assert!(
                is_near(later.velocity, pushed.velocity, 1e-6),
                "{later:?} after {pushed:?}"
            );
        }
    }
}

#[test]
fn a_push_moves_its_part_and_the_whole_body() {
    let body = doll();
    let hand = part_index(&body, "hand");
    let mut world = in_the_air(&body, false);
    let parts = step(&mut world, &pushing(&body, &[push(hand, [0.0, 0.0, 30.0])])).parts;
    let speeds = parts.iter().map(|part| part.velocity[2]);
    let fastest = speeds.fold(f32::MIN, f32::max);
    assert!((parts[hand].velocity[2] - fastest).abs() <= f32::EPSILON);
    let total: f32 = body.parts.iter().map(|part| part.mass).sum();
    let mean = velocity(&body, &parts).to_array();
    assert!(
        is_near(mean, [0.0, 0.0, 0.5 / total], 0.05 / total),
        "{mean:?}"
    );
}

#[test]
fn the_helper_lifts_the_pelvis_for_one_step() {
    let body = human();
    let mut world = in_the_air(&body, true);
    let weight = 9.81 * body.parts.iter().map(|part| part.mass).sum::<f32>();
    let mut held = Controls::rest(&body);
    held.helper.force = [0.0, weight, 0.0];
    let speed = velocity(&body, &step(&mut world, &held).parts);
    assert!(speed.length() <= 0.01, "{speed} m/s while held");
    let speed = velocity(&body, &step(&mut world, &Controls::rest(&body)).parts);
    let fall = [0.0, -9.81 / 60.0, 0.0];
    assert!(
        is_near(speed.to_array(), fall, 0.01),
        "{speed} m/s after one step of falling"
    );
}

#[test]
fn the_helper_turns_the_pelvis_for_one_step() {
    let half = [0.15, 0.1, 0.05];
    let body = one_part(Shape::Box { half_extents: half }, 0.8);
    let mut world = in_the_air(&body, false);
    let inertia = MASS / 3.0 * (half[0] * half[0] + half[2] * half[2]);
    let mut turned = Controls::rest(&body);
    turned.helper.torque = [0.0, 60.0 * inertia, 0.0];
    let spin = step(&mut world, &turned).parts[0].angular_velocity;
    assert!(is_near(spin, [0.0, 1.0, 0.0], 0.01), "{spin:?}");
    for _ in 0..10 {
        let later = step(&mut world, &Controls::rest(&body)).parts[0].angular_velocity;
        assert!(is_near(later, spin, 1e-4), "{later:?} after {spin:?}");
    }
}

#[test]
fn an_old_step_buffer_leaves_nothing_behind() {
    let human = human();
    let mut of_human = world(&human, &scene(FLAT));
    let mut buffer = empty_step();
    let mut controls = Controls::rest(&human);
    controls.helper.force = [0.0, 1.0, 0.0];
    for _ in 0..60 {
        of_human.step(&controls, &mut buffer).expect("a step");
    }
    assert_ne!(buffer.contacts, []);
    buffer.rewards = vec![1.0, 2.0];

    let doll = doll();
    let controls = Controls::rest(&doll);
    let wanted = step(&mut world(&doll, &scene(FLAT)), &controls);
    let mut of_doll = world(&doll, &scene(FLAT));
    of_doll.step(&controls, &mut buffer).expect("a step");
    assert_eq!(buffer, wanted);
    assert_eq!(buffer.rewards, [0.0; 0]);
}

#[test]
fn a_step_writes_into_the_memory_it_was_given() {
    let body = human();
    let mut world = world(&body, &scene(FLAT));
    let mut buffer = empty_step();
    buffer.contacts.reserve(1000);
    let controls = Controls::rest(&body);
    world.step(&controls, &mut buffer).expect("a step");
    let places = |step: &Step| {
        (
            step.parts.as_ptr(),
            step.targets.as_ptr(),
            step.contacts.as_ptr(),
        )
    };
    let first = places(&buffer);
    for _ in 0..60 {
        world.step(&controls, &mut buffer).expect("a step");
        assert_eq!(places(&buffer), first);
    }
    assert_ne!(buffer.contacts, []);
}

type IsWanted = fn(&SimError) -> bool;

/// Controls no world of the doll takes, each with a test for its error.
fn wrong_controls(body: &Body) -> Vec<(Controls, IsWanted)> {
    let with = |change: fn(&mut Controls)| {
        let mut controls = Controls::rest(body);
        // Something that would move the doll if a part of the controls were used.
        controls.targets[0].angle = 0.3;
        controls.helper.force = [0.0, 100.0, 0.0];
        controls.pushes = vec![push(1, [50.0, 0.0, 0.0])];
        change(&mut controls);
        controls
    };
    let count: IsWanted = |e| matches!(e, SimError::TargetCount { expected: 7, .. });
    let targets: IsWanted = |e| matches!(e, SimError::ControlNotFinite { what: "targets" });
    let helper: IsWanted = |e| matches!(e, SimError::ControlNotFinite { what: "helper" });
    let pushes: IsWanted = |e| matches!(e, SimError::ControlNotFinite { what: "pushes" });
    let part: IsWanted = |e| matches!(e, SimError::PushPart { part: 5, parts: 5 });
    vec![
        (with(|c| c.targets.truncate(6)), count),
        (with(|c| c.targets.push(c.targets[0])), count),
        (with(|c| c.targets[6].angle = f32::NAN), targets),
        (with(|c| c.targets[6].velocity = f32::INFINITY), targets),
        (with(|c| c.helper.force[1] = f32::NAN), helper),
        (with(|c| c.helper.torque[2] = f32::NAN), helper),
        (with(|c| c.pushes.push(push(5, [1.0; 3]))), part),
        (
            with(|c| c.pushes.push(push(4, [0.0, f32::NAN, 0.0]))),
            pushes,
        ),
    ]
}

#[test]
fn wrong_controls_step_nothing() {
    let body = doll();
    let good = Controls::rest(&body);
    let (mut tried, mut untouched) = (world(&body, &scene(FLAT)), world(&body, &scene(FLAT)));
    let mut buffer = step(&mut tried, &good);
    assert_eq!(buffer, step(&mut untouched, &good));
    let before = buffer.clone();
    for (controls, is_wanted) in wrong_controls(&body) {
        let error = tried
            .step(&controls, &mut buffer)
            .expect_err("wrong controls");
        assert!(is_wanted(&error), "{error}");
        assert_eq!(tried.steps_done(), 1, "{error}");
        assert_eq!(buffer, before, "{error}");
    }
    assert_eq!(step(&mut tried, &good), step(&mut untouched, &good));
}

// Rapier breaks only for a part of less than 1 kg, where force / mass overflows; the hand has 0.5 kg.
// A heavier part gets an absurd but finite state, which is recorded as it is.
#[test]
fn a_broken_simulation_is_no_error() {
    let body = doll();
    let hand = part_index(&body, "hand");
    let mut world = in_the_air(&body, false);
    let mut controls = pushing(&body, &[push(hand, [f32::MAX, 0.0, 0.0])]);
    for number in 0..10 {
        let out = step(&mut world, &controls);
        assert_eq!(out.step, number);
        let state = out.parts[hand];
        let numbers = [state.position, state.velocity, state.angular_velocity];
        assert!(
            numbers.iter().flatten().all(|n| n.is_nan()),
            "step {number}: {state:?}"
        );
        assert!(
            state.rotation.iter().all(|n| n.is_nan()),
            "step {number}: {state:?}"
        );
        assert!(world.max_joint_gap().is_nan(), "step {number}");
        controls = Controls::rest(&body);
    }
}

#[test]
fn the_joint_gap_is_that_of_the_doll() {
    let body = doll();
    let mut start = rest_states(&body);
    start[part_index(&body, "hand")].position[2] += 0.3;
    let world = World::new(&body, &clip_scene(), &settings::standard(), Some(&start))
        .expect("a valid start");
    let gap = world.max_joint_gap();
    assert!((gap - 0.3).abs() <= 1e-5, "the gap is {gap} m");
}

fn shove(part: &str) -> Shove {
    Shove {
        part: part.to_owned(),
        start_step: 0,
        steps: 5,
        force: [300.0, 0.0, 0.0],
    }
}

#[test]
fn an_invalid_body_or_scene_or_shove_is_refused() {
    let mut bad_body = doll();
    bad_body.parts[0].mass = -1.0;
    let mut bad_scene = scene(FLAT);
    bad_scene.steps = 0;
    let mut bad_shove = scene(FLAT);
    bad_shove.shoves = Some(vec![shove("tail")]);
    for (body, scene, place) in [
        (&bad_body, &scene(FLAT), "parts[0].mass"),
        (&doll(), &bad_scene, "steps"),
        (&doll(), &bad_shove, "shoves[0].part"),
    ] {
        let error = refused(body, scene, None);
        assert!(matches!(error, SimError::Format(_)), "{error}");
        assert!(error.to_string().contains(place), "{error}");
    }
}

#[test]
fn settings_this_build_cannot_run_are_refused() {
    let mut settings = settings::standard();
    settings.rapier_version = "0.1.0".to_owned();
    let error = World::new(&doll(), &scene(FLAT), &settings, None)
        .err()
        .expect("another version");
    assert!(matches!(error, SimError::Settings { .. }), "{error}");
}

/// What was logged, shared with the logger.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("the log").write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn shoves_and_helper_of_the_scene_are_logged_and_not_applied() {
    let body = doll();
    let mut busy = scene(FLAT);
    busy.shoves = Some(vec![shove("chest"), shove("head")]);
    busy.helper = Some(HelperSettings {
        hip_height: 0.9,
        stiffness: 400.0,
        damping: 40.0,
        upright_stiffness: 200.0,
        upright_damping: 20.0,
        max_up_force: 300.0,
        max_side_force: 100.0,
        max_upright_torque: 80.0,
    });
    let log = Log::default();
    let writer = log.clone();
    let logger = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .finish();
    let (mut busy, mut plain) = tracing::subscriber::with_default(logger, || {
        (world(&body, &busy), world(&body, &scene(FLAT)))
    });
    let bytes = log.0.lock().expect("the log").clone();
    let text = String::from_utf8(bytes).expect("a log of text");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines.iter().all(|line| line.contains("WARN")), "{text}");
    assert!(lines[0].contains("shoves"), "{text}");
    assert!(lines[1].contains("helper"), "{text}");

    let controls = Controls::rest(&body);
    for _ in 0..5 {
        assert_eq!(step(&mut busy, &controls), step(&mut plain, &controls));
    }
}

#[test]
fn a_world_is_send() {
    fn send<T: Send>() {}
    send::<World>();
}

#[test]
fn worlds_can_be_built_and_dropped_many_times() {
    let body = human();
    let scene = scene(BUMPY);
    let first_steps = || {
        let mut world = world(&body, &scene);
        let controls = Controls::rest(&body);
        (0..10)
            .map(|_| step(&mut world, &controls))
            .collect::<Vec<Step>>()
    };
    let first = first_steps();
    for _ in 0..198 {
        drop(world(&body, &scene));
    }
    assert_eq!(first_steps(), first);
}
