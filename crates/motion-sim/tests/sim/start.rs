//! Where a body starts in a scene.

use std::f32::consts::FRAC_PI_2;

use motion_formats::body::Body;
use motion_formats::episode::PartState;
use motion_sim::doll::{PairFilter, rest_states};
use motion_sim::world::empty_step;
use motion_sim::{Controls, SimError, World, ground, settings};
use rapier3d::prelude::{ContactPair, Rotation, Vector};

use crate::support::{
    BUMPY, Directions, FLAT, clip_scene, doll, human, insert, part_index, refused, run, scene,
    world,
};

const TOLERANCE: f32 = 1e-5;

fn assert_close(found: &[f32], wanted: &[f32]) {
    assert_eq!(found.len(), wanted.len());
    let same = found
        .iter()
        .zip(wanted)
        .all(|(a, b)| (a - b).abs() <= TOLERANCE);
    assert!(same, "{found:?} instead of {wanted:?}");
}

/// The doll with its pelvis away from the vertical axis.
fn doll_beside_the_origin() -> Body {
    let mut body = doll();
    let shift = Vector::new(0.7, 0.0, -0.4);
    for part in &mut body.parts {
        part.position = (Vector::from_array(part.position) + shift).to_array();
    }
    for joint in &mut body.joints {
        joint.anchor = (Vector::from_array(joint.anchor) + shift).to_array();
    }
    body
}

/// The states of a body somewhere in the air, turned and moving.
fn thrown(body: &Body) -> Vec<PartState> {
    let turn = Rotation::from_axis_angle(Vector::new(1.0, 2.0, -0.5).normalize(), 0.8);
    let mut states = rest_states(body);
    for state in &mut states {
        let at = turn * Vector::from_array(state.position) + Vector::new(1.0, 5.0, -2.0);
        state.position = at.to_array();
        state.rotation = turn.to_array();
        state.velocity = [1.0, 2.0, 3.0];
        state.angular_velocity = [-0.1, 0.2, 0.3];
    }
    states
}

// AC: MP-02.3
#[test]
fn the_pelvis_starts_above_the_position() {
    let body = doll_beside_the_origin();
    let pelvis = part_index(&body, "pelvis");
    let mut scene = scene(FLAT);
    scene.start.position = [3.0, -2.0];
    scene.start.yaw = 0.7;
    let world = world(&body, &scene);
    let start = world.start();
    assert_eq!(start.len(), body.parts.len());
    let height = body.parts[pelvis].position[1];
    assert_close(&start[pelvis].position, &[3.0, height, -2.0]);

    let (sin, cos) = 0.7_f32.sin_cos();
    let half = 0.35_f32;
    for (part, state) in body.parts.iter().zip(start) {
        let [x, y, z] = part.position;
        let (x, z) = (
            x - body.parts[pelvis].position[0],
            z - body.parts[pelvis].position[2],
        );
        let wanted = [3.0 + cos * x + sin * z, y, -2.0 - sin * x + cos * z];
        assert_close(&state.position, &wanted);
        assert_close(&state.rotation, &[0.0, half.sin(), 0.0, half.cos()]);
        assert_eq!(state.velocity, [0.0; 3]);
        assert_eq!(state.angular_velocity, [0.0; 3]);
    }
}

#[test]
fn a_quarter_turn_brings_the_front_to_plus_x() {
    let mut body = doll();
    let head = part_index(&body, "head");
    body.parts[head].position[2] += 0.05;
    let mut scene = scene(FLAT);
    scene.start.yaw = FRAC_PI_2;
    let world = world(&body, &scene);
    let height = body.parts[head].position[1];
    assert_close(&world.start()[head].position, &[0.05, height, 0.0]);
}

// AC: MP-02.3
#[test]
fn bumpy_ground_raises_the_start_by_its_height() {
    for body in [doll(), human()] {
        let start = world(&body, &scene(BUMPY)).start().to_vec();
        for (state, flat) in start.iter().zip(rest_states(&body)) {
            let [x, y, z] = flat.position;
            assert_close(&state.position, &[x, y + 0.05, z]);
        }

        // The world hides its contacts without an impulse, so the same start goes into a bare one.
        let mut bare = settings::physics_world(&settings::standard()).expect("standard settings");
        ground::insert(&mut bare, &BUMPY).expect("a valid ground");
        let mut filter = PairFilter::default();
        insert(&mut bare, &mut filter, &body, &start);
        run(&mut bare, &filter, 1);
        let points = bare
            .contact_pairs()
            .flat_map(ContactPair::manifolds)
            .flat_map(|manifold| &manifold.points);
        for point in points {
            assert!(point.dist >= -0.001, "{}: {} m", body.name, point.dist);
        }
    }
}

#[test]
fn a_clip_start_takes_the_states_given() {
    let body = doll();
    let states = thrown(&body);
    let mut scene = clip_scene();
    // The states are already placed in the scene: this must not move them again.
    scene.start.position = [3.0, -2.0];
    scene.start.yaw = 0.7;
    scene.ground = BUMPY;
    let settings = settings::standard();
    let mut world = World::new(&body, &scene, &settings, Some(&states)).expect("a valid start");
    assert_eq!(world.start(), states);

    let mut step = empty_step();
    world
        .step(&Controls::rest(&body), &mut step)
        .expect("a step");
    let pelvis = part_index(&body, "pelvis");
    let moved = Vector::from_array(step.parts[pelvis].position)
        - Vector::from_array(states[pelvis].position);
    let wanted = Vector::new(1.0, 2.0, 3.0) / 60.0;
    assert!((moved - wanted).length() <= 0.01, "moved by {moved}");
}

#[test]
fn a_rotation_of_almost_length_1_is_normalised() {
    let body = doll();
    let mut states = thrown(&body);
    let exact = states[2].rotation;
    states[2].rotation = exact.map(|q| q * 1.0009);
    let settings = settings::standard();
    let world = World::new(&body, &clip_scene(), &settings, Some(&states)).expect("a valid start");
    let start = world.start().to_vec();
    assert_close(&start[2].rotation, &exact);
    let length = start[2].rotation.iter().map(|q| q * q).sum::<f32>();
    assert!((length - 1.0).abs() <= 1e-6, "{length}");
}

// Normalising a rotation twice can change its last bit.
#[test]
fn the_start_of_an_episode_starts_it_again() {
    let body = doll();
    let settings = settings::standard();
    let mut turns = Directions::new(3);
    for _ in 0..50 {
        let mut states = thrown(&body);
        for state in &mut states {
            let turn = Rotation::from_axis_angle(turns.next_unit(), 1.3);
            state.rotation = turn.to_array().map(|q| q * 1.0005);
        }
        let new = |start: &[PartState]| {
            World::new(&body, &clip_scene(), &settings, Some(start)).expect("a valid start")
        };
        let start = new(&states).start().to_vec();
        assert_eq!(new(&start).start(), start);
    }
}

#[test]
fn wrong_starts_are_refused() {
    let body = doll();
    let good = thrown(&body);
    let with = |change: fn(&mut PartState)| {
        let mut states = good.clone();
        change(&mut states[3]);
        refused(&body, &clip_scene(), Some(&states))
    };

    let error = refused(&body, &clip_scene(), None);
    assert!(matches!(error, SimError::StartMissing), "{error}");
    let error = refused(&body, &scene(FLAT), Some(&good));
    assert!(matches!(error, SimError::StartNotWanted), "{error}");
    let error = refused(&body, &clip_scene(), Some(&good[1..]));
    assert!(
        matches!(
            error,
            SimError::StateCount {
                expected: 5,
                found: 4
            }
        ),
        "{error}"
    );
    let not_finite: [fn(&mut PartState); 4] = [
        |s| s.position[1] = f32::INFINITY,
        |s| s.rotation[3] = f32::NAN,
        |s| s.velocity[0] = f32::NAN,
        |s| s.angular_velocity[2] = f32::NEG_INFINITY,
    ];
    for change in not_finite {
        let error = with(change);
        assert!(
            matches!(error, SimError::StartNotFinite { part: 3 }),
            "{error}"
        );
    }
    let wrong_length: [fn(&mut PartState); 4] = [
        |s| s.rotation = [0.0; 4],
        |s| s.rotation = [0.0, 0.0, 0.0, 1.002],
        |s| s.rotation = [0.0, 0.0, 0.998, 0.0],
        |s| s.rotation = [f32::MAX; 4],
    ];
    for change in wrong_length {
        let error = with(change);
        assert!(
            matches!(error, SimError::StartRotation { part: 3 }),
            "{error}"
        );
    }
}
