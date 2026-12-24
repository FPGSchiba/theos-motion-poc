//! The contacts of a step, as records of an episode.

use motion_formats::body::{Body, Shape};
use motion_formats::episode::{Contact, ContactOther, PartState};
use motion_formats::ground::Ground;
use motion_sim::doll::{Doll, PairFilter, rest_states};
use motion_sim::{contacts, ground, settings};
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, PhysicsWorld, Pose, RigidBodyBuilder, Rotation, Vector,
};

use crate::support::{self, BUMPY, FLAT, MASS, human, insert, one_part, part_index, weightless};

const RADIUS: f32 = 0.1;
/// What gravity gives a body of 1 kg in one step, in N·s.
const WEIGHT_PER_STEP: f32 = 9.81 / 60.0;

/// A doll on a ground.
struct Scene {
    world: PhysicsWorld,
    filter: PairFilter,
    doll: Doll,
    ground: ColliderHandle,
}

impl Scene {
    fn new(body: &Body, start: &[PartState], ground: &Ground) -> Self {
        let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
        let mut filter = PairFilter::default();
        let ground = ground::insert(&mut world, ground).expect("a valid ground");
        let doll = insert(&mut world, &mut filter, body, start);
        Self {
            world,
            filter,
            doll,
            ground,
        }
    }

    fn run(&mut self, steps: usize) {
        support::run(&mut self.world, &self.filter, steps);
    }

    fn contacts(&self) -> Vec<Contact> {
        let mut out = Vec::new();
        contacts::read(&self.world, self.doll.colliders(), self.ground, &mut out);
        out
    }

    fn states(&self) -> Vec<PartState> {
        support::states(&self.doll, &self.world)
    }
}

/// One part at `height`, turned about Y and moving along x.
fn start(height: f32, yaw: f32, speed: f32) -> [PartState; 1] {
    [PartState {
        position: [0.0, height, 0.0],
        rotation: Rotation::from_rotation_y(yaw).to_array(),
        velocity: [speed, 0.0, 0.0],
        angular_velocity: [0.0; 3],
    }]
}

/// The human on its back, just above bumps, holding its rest pose.
fn human_falling_on_its_back() -> (Body, Scene) {
    let body = human();
    let turn = Rotation::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let pelvis = Vector::from_array(body.parts[part_index(&body, "pelvis")].position);
    let mut start = rest_states(&body);
    for state in &mut start {
        let at = turn * (Vector::from_array(state.position) - pelvis);
        state.position = (at + Vector::new(0.0, 0.3, 0.0)).to_array();
        state.rotation = turn.to_array();
    }
    let scene = Scene::new(&body, &start, &BUMPY);
    (body, scene)
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (Vector::from_array(a) - Vector::from_array(b)).length()
}

fn assert_impulse(found: f32, wanted: f32, share: f32) {
    assert!(
        (found - wanted).abs() <= share * wanted,
        "the impulse is {found} N·s, not {wanted} N·s"
    );
}

/// Part first, then the ground, then the other parts by index.
fn key(contact: &Contact) -> (u32, Option<u32>) {
    let other = match contact.other {
        ContactOther::Ground => None,
        ContactOther::Part(other) => Some(other),
    };
    (contact.part, other)
}

#[test]
fn a_resting_ball_pushes_with_its_weight() {
    let body = one_part(Shape::Ball { radius: RADIUS }, 0.8);
    let mut scene = Scene::new(&body, &start(RADIUS, 0.0, 0.0), &FLAT);
    scene.run(120);
    let found = scene.contacts();
    assert_eq!(found.len(), 1, "{found:?}");
    let contact = found[0];
    assert_eq!((contact.part, contact.other), (0, ContactOther::Ground));
    assert!(distance(contact.normal, [0.0, 1.0, 0.0]) <= 1e-3);
    let [x, _, z] = scene.states()[0].position;
    assert!(contact.point[1].abs() <= 0.005, "{contact:?}");
    assert!((contact.point[0] - x).abs() <= 1e-3, "{contact:?}");
    assert!((contact.point[2] - z).abs() <= 1e-3, "{contact:?}");
    assert_impulse(contact.impulse, MASS * WEIGHT_PER_STEP, 0.02);
}

#[test]
fn a_ground_inserted_after_the_ball_is_read_alike() {
    // The ball slides, so that the points on the two sides are apart after the step.
    let body = one_part(Shape::Ball { radius: RADIUS }, 0.0);
    let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
    let mut filter = PairFilter::default();
    let doll = insert(&mut world, &mut filter, &body, &start(RADIUS, 0.0, 3.0));
    let ground = Ground::Flat { friction: 0.0 };
    let ground = ground::insert(&mut world, &ground).expect("a valid ground");
    support::run(&mut world, &filter, 120);
    let mut found = Vec::new();
    contacts::read(&world, doll.colliders(), ground, &mut found);
    assert_eq!(found.len(), 1, "{found:?}");
    let contact = found[0];
    assert_eq!((contact.part, contact.other), (0, ContactOther::Ground));
    assert!(
        distance(contact.normal, [0.0, 1.0, 0.0]) <= 1e-3,
        "{contact:?}"
    );
    let [x, y, z] = support::states(&doll, &world)[0].position;
    assert!(x > 5.0, "the ball slides, but is at {x} m");
    let off = distance(contact.point, [x, y - RADIUS, z]);
    assert!(off <= 0.005, "the point is {off} m from the lowest one");
    assert_impulse(contact.impulse, MASS * WEIGHT_PER_STEP, 0.02);
}

#[test]
fn the_point_moves_with_the_part() {
    let body = one_part(Shape::Ball { radius: RADIUS }, 0.0);
    let ground = Ground::Flat { friction: 0.0 };
    let mut scene = Scene::new(&body, &start(RADIUS, 0.0, 3.0), &ground);
    let mut touched = 0;
    for _ in 0..60 {
        scene.run(1);
        let state = scene.states()[0];
        assert!((state.velocity[0] - 3.0).abs() <= 0.01, "the ball slides");
        let [x, y, z] = state.position;
        for contact in scene.contacts() {
            touched += 1;
            let off = distance(contact.point, [x, y - RADIUS, z]);
            assert!(off <= 0.005, "the point is {off} m from the lowest one");
        }
    }
    assert!(touched >= 30, "only {touched} contacts in 60 steps");
}

#[test]
fn a_box_standing_turned_has_its_corners_as_points() {
    let half = [0.15, 0.1, 0.05];
    let body = one_part(Shape::Box { half_extents: half }, 0.8);
    let mut scene = Scene::new(&body, &start(half[1], 0.6, 0.0), &FLAT);
    scene.run(120);
    let state = scene.states()[0];
    let pose = Pose::from_parts(
        Vector::from_array(state.position),
        Rotation::from_array(state.rotation),
    );
    let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(x, z)| {
        let corner = Vector::new(x * half[0], -half[1], z * half[2]);
        pose.transform_point(corner).to_array()
    });
    let found = scene.contacts();
    assert!(found.len() >= 3, "a box stands on 3 points: {found:?}");
    for contact in &found {
        let near = |corner: &[f32; 3]| distance(contact.point, *corner) <= 0.005;
        assert!(
            corners.iter().any(near),
            "{contact:?} is at none of {corners:?}"
        );
    }
    let sum = found.iter().map(|c| c.impulse).sum();
    assert_impulse(sum, MASS * WEIGHT_PER_STEP, 0.02);
}

/// Adds a part of 2 kg at a height.
fn add(world: &mut PhysicsWorld, y: f32, shape: ColliderBuilder) -> ColliderHandle {
    let body = RigidBodyBuilder::dynamic()
        .translation(Vector::new(0.0, y, 0.0))
        .can_sleep(false);
    world.insert(body, shape.mass(MASS)).1
}

/// The contacts between parts. All contacts, those with the ground too, must be in order.
fn between_parts(
    world: &PhysicsWorld,
    parts: &[ColliderHandle],
    ground: ColliderHandle,
) -> Vec<Contact> {
    let mut out = Vec::new();
    contacts::read(world, parts, ground, &mut out);
    assert!(out.is_sorted_by_key(key), "{out:?}");
    out.retain(|contact| contact.other != ContactOther::Ground);
    out
}

#[test]
fn two_parts_touch_once_with_the_lower_index_first() {
    let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
    let ground = ground::insert(&mut world, &FLAT).expect("a valid ground");
    let below = add(&mut world, 0.1, ColliderBuilder::cuboid(0.2, 0.1, 0.2));
    let above = add(&mut world, 0.2 + RADIUS, ColliderBuilder::ball(RADIUS));
    support::run(&mut world, &PairFilter::default(), 120);
    // The normal points from `other` to `part`: down when the part below comes first.
    for (parts, up) in [([below, above], -1.0), ([above, below], 1.0)] {
        let found = between_parts(&world, &parts, ground);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].part, found[0].other), (0, ContactOther::Part(1)));
        assert!(distance(found[0].normal, [0.0, up, 0.0]) <= 1e-3);
        assert!((found[0].point[1] - 0.2).abs() <= 0.005, "{found:?}");
        assert_impulse(found[0].impulse, MASS * WEIGHT_PER_STEP, 0.02);
    }
}

#[test]
fn the_point_is_on_the_part_with_the_lower_index() {
    let mut world = weightless();
    let ground = ground::insert(&mut world, &FLAT).expect("a valid ground");
    let below = add(&mut world, 5.0, ColliderBuilder::cuboid(0.2, 0.1, 0.2));
    // The ball starts 2 cm inside the box, so the two surfaces are apart, and moves further in:
    // Rapier pushes resting bodies apart without an impulse.
    let above = add(&mut world, 5.18, ColliderBuilder::ball(RADIUS));
    let ball = world.colliders[above].parent().expect("a body");
    world.bodies[ball].set_linvel(Vector::new(0.0, -1.0, 0.0), true);
    support::run(&mut world, &PairFilter::default(), 1);
    let height = |part: ColliderHandle| world.colliders[part].translation().y;
    let (top, bottom) = (height(below) + 0.1, height(above) - RADIUS);
    assert!(top - bottom > 0.01, "the surfaces are {top} and {bottom}");
    for (parts, surface) in [([below, above], top), ([above, below], bottom)] {
        let found = between_parts(&world, &parts, ground);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!((found[0].point[1] - surface).abs() <= 1e-3, "{found:?}");
    }
}

#[test]
fn contacts_are_ordered_by_part_and_then_ground_first() {
    let (_, mut scene) = human_falling_on_its_back();
    scene.run(200);
    let found = scene.contacts();
    assert!(found.len() >= 3, "{found:?}");
    assert!(found.iter().all(|c| c.impulse > 0.0), "{found:?}");
    assert!(found.is_sorted_by_key(key), "{found:?}");
}

// Rapier merges the contacts with a heightfield; the plain manifolds then hold impulses of 0.
#[test]
fn the_impulses_are_not_those_of_the_plain_manifolds() {
    let (body, mut scene) = human_falling_on_its_back();
    scene.run(200);
    let mut sum = 0.0;
    for _ in 0..60 {
        scene.run(1);
        let found = scene.contacts();
        let on_ground = found.iter().filter(|c| c.other == ContactOther::Ground);
        sum += on_ground.map(|c| c.impulse).sum::<f32>();
    }
    let mass: f32 = body.parts.iter().map(|part| part.mass).sum();
    assert_impulse(sum, mass * 60.0 * WEIGHT_PER_STEP, 0.1);
}

#[test]
fn old_contacts_are_dropped() {
    let body = one_part(Shape::Ball { radius: RADIUS }, 0.8);
    let mut scene = Scene::new(&body, &start(RADIUS, 0.0, 0.0), &FLAT);
    scene.run(120);
    let mut out = scene.contacts();
    assert_eq!(out.len(), 1);
    let wanted = out.clone();
    contacts::read(&scene.world, scene.doll.colliders(), scene.ground, &mut out);
    assert_eq!(out, wanted);
}

// Rapier rolls such a part back to its last finite pose and disables it.
#[test]
fn a_part_that_went_non_finite_has_no_contacts() {
    let body = one_part(Shape::Ball { radius: RADIUS }, 0.8);
    let mut scene = Scene::new(&body, &start(RADIUS, 0.0, 0.0), &FLAT);
    scene.run(120);
    assert_eq!(scene.contacts().len(), 1);
    let ball = scene.doll.parts()[0];
    scene.world.bodies[ball].add_force(Vector::new(f32::INFINITY, 0.0, 0.0), true);
    for step in 0..5 {
        scene.run(1);
        assert!(scene.states()[0].position[0].is_nan(), "step {step}");
        assert_eq!(scene.contacts(), [], "step {step}");
    }
}
