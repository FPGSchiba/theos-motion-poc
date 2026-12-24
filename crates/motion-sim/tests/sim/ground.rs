//! The ground: its shape, its heights and its friction.

use motion_formats::ground::{self, Ground, HeightGrid};
use motion_sim::SimError;
use motion_sim::settings;
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, PhysicsWorld, QueryFilter, Ray, RigidBodyBuilder, Vector,
};

const SIZE: f32 = 10.0;
const CELL: f32 = 0.25;
const HEIGHT: f32 = 0.05;
const FRICTION: f32 = 0.9;

fn flat() -> Ground {
    Ground::Flat { friction: FRICTION }
}

fn bumpy() -> Ground {
    Ground::Bumpy {
        friction: FRICTION,
        height: HEIGHT,
        cell: CELL,
        size: SIZE,
        seed: 7,
    }
}

/// A world with the ground in it, stepped once so that rays can see it.
fn world_with(ground: &Ground) -> (PhysicsWorld, ColliderHandle) {
    let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
    let handle = motion_sim::ground::insert(&mut world, ground).expect("a valid ground");
    world.step();
    (world, handle)
}

/// The height at which a ray from 1 m above `(x, z)` hits the ground.
fn hit_height(world: &PhysicsWorld, x: f32, z: f32) -> Option<f32> {
    let ray = Ray::new(Vector::new(x, 1.0, z), Vector::new(0.0, -1.0, 0.0));
    world
        .cast_ray(&ray, 2.0, true, QueryFilter::default())
        .map(|(_, toi)| 1.0 - toi)
}

fn grid() -> HeightGrid {
    ground::heights(&bumpy())
        .expect("a valid ground")
        .expect("a bumpy ground has heights")
}

/// The world coordinate of grid index `i`.
fn coordinate(i: usize) -> f32 {
    // The indices are small; the cast is exact.
    -SIZE / 2.0 + f32::from(u16::try_from(i).expect("a small index")) * CELL
}

// AC: MP-02.3
#[test]
fn a_ball_rests_on_the_flat_ground() {
    let (mut world, _) = world_with(&flat());
    let ball =
        world.insert_body(RigidBodyBuilder::dynamic().translation(Vector::new(0.0, 0.5, 0.0)));
    world.insert_collider(ColliderBuilder::ball(0.1), Some(ball));
    for _ in 0..120 {
        world.step();
    }
    let y = world.bodies[ball].translation().y;
    assert!((y - 0.1).abs() < 0.005, "the ball rests at y = {y}");
}

// AC: MP-02.3
#[test]
fn rays_hit_the_heights_of_the_grid() {
    let (world, _) = world_with(&bumpy());
    let grid = grid();
    let at = |x: usize, z: usize| grid.at(x, z).expect("a point of the grid");
    assert!(
        (at(3, 20) - at(20, 3)).abs() > 0.005,
        "the test needs a point whose swap differs"
    );
    for (x, z) in [(3, 20), (20, 3), (33, 12), (10, 5)] {
        let hit = hit_height(&world, coordinate(x) + 0.001, coordinate(z) + 0.001)
            .unwrap_or_else(|| panic!("no hit at ({x}, {z})"));
        assert!(
            (hit - at(x, z)).abs() < 0.001,
            "point ({x}, {z}): ray {hit}, grid {}",
            at(x, z)
        );
    }
}

// AC: MP-02.3
#[test]
fn every_height_is_within_5_cm() {
    let (world, _) = world_with(&bumpy());
    let mut hits = Vec::new();
    for i in 0..200_u16 {
        let x = -4.9 + 9.8 * f32::from(i) / 200.0;
        let z = -4.9 + 9.8 * f32::from(i * 37 % 200) / 200.0;
        let hit = hit_height(&world, x, z).expect("the ray hits");
        assert!(hit.abs() <= HEIGHT + 1e-4, "ray at ({x}, {z}) hit {hit}");
        hits.push(hit);
    }
    // Flat ground would pass the bound above; the bumps must really be there.
    assert!(hits.iter().any(|&h| h > 0.02), "no bump above +2 cm");
    assert!(hits.iter().any(|&h| h < -0.02), "no hollow below -2 cm");
}

#[test]
fn the_friction_is_that_of_the_scene() {
    for ground in [flat(), bumpy()] {
        let (world, handle) = world_with(&ground);
        assert!((world.colliders[handle].friction() - FRICTION).abs() < 1e-6);
    }
}

#[test]
fn an_invalid_ground_is_refused() {
    let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
    let ground = Ground::Bumpy {
        friction: FRICTION,
        height: HEIGHT,
        cell: 0.3,
        size: 10.0,
        seed: 7,
    };
    let result = motion_sim::ground::insert(&mut world, &ground);
    assert!(matches!(result, Err(SimError::Format(_))), "got {result:?}");
}
