//! The wrench of the helper (§5.3), with hand-worked numbers. Everything is synthetic.

use glam::{DQuat, DVec3};
use motion_clips::RootState;
use motion_clips::rotation::{about_y, array, exp};
use motion_drive::helper;
use motion_formats::episode::{HelperWrench, PartState};
use motion_formats::scene::HelperSettings;

fn settings() -> HelperSettings {
    HelperSettings {
        hip_height: 1.0,
        stiffness: 1000.0,
        damping: 100.0,
        side_stiffness: 200.0,
        side_damping: 20.0,
        upright_stiffness: 50.0,
        upright_damping: 5.0,
        max_up_force: 1e6,
        max_side_force: 1e6,
        max_upright_torque: 1e6,
    }
}

fn goal() -> RootState {
    RootState {
        position: [0.0, 1.0, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        velocity: [0.0; 3],
        angular_velocity: [0.0; 3],
    }
}

fn pelvis() -> PartState {
    PartState {
        position: [0.0, 1.0, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        velocity: [0.0; 3],
        angular_velocity: [0.0; 3],
    }
}

fn about(axis: DVec3, angle: f64) -> [f32; 4] {
    array(exp(axis * angle))
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(a, b)| (a - b).abs() <= 1e-3 * b.abs().max(1.0))
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

fn wrench(settings: &HelperSettings, goal: &RootState, pelvis: &PartState) -> HelperWrench {
    helper::wrench(settings, goal, pelvis)
}

// AC: MP-08.2
#[test]
fn the_lift_follows_height_and_speed_and_never_pulls_down() {
    let low = PartState {
        position: [0.0, 0.9, 0.0],
        velocity: [0.0, 0.2, 0.0],
        ..pelvis()
    };
    let w = wrench(&settings(), &goal(), &low);
    assert!(near(w.force, [0.0, 80.0, 0.0]), "{:?}", w.force);

    let high = PartState {
        position: [0.0, 1.1, 0.0],
        ..pelvis()
    };
    assert_eq!(wrench(&settings(), &goal(), &high).force, [0.0; 3]);

    let capped = HelperSettings {
        max_up_force: 50.0,
        ..settings()
    };
    let w = wrench(&capped, &goal(), &low);
    assert!(near(w.force, [0.0, 50.0, 0.0]), "{:?}", w.force);
}

// AC: MP-08.2
#[test]
fn the_lift_holds_the_hip_height_not_the_height_of_the_goal() {
    let goal = RootState {
        position: [0.0, 1.3, 0.0],
        ..goal()
    };
    let low = PartState {
        position: [0.0, 0.9, 0.0],
        ..pelvis()
    };
    let w = wrench(&settings(), &goal, &low);
    assert!(near(w.force, [0.0, 100.0, 0.0]), "{:?}", w.force);
}

// AC: MP-08.2
#[test]
fn the_sideways_force_pulls_along_the_goal_in_the_ground_plane() {
    let goal = RootState {
        position: [0.3, 1.5, 0.4],
        velocity: [1.0, 0.0, 0.0],
        ..goal()
    };
    let w = wrench(&settings(), &goal, &pelvis());
    // Δp = (0.3, 0.4), Δv = (1, 0): 200·Δp + 20·Δv = (80, 80); the height adds nothing.
    assert!(near(w.force, [80.0, 0.0, 80.0]), "{:?}", w.force);

    let capped = HelperSettings {
        max_side_force: 10.0,
        ..settings()
    };
    let w = wrench(&capped, &goal, &pelvis());
    assert!((length(w.force) - 10.0).abs() < 1e-3, "{:?}", w.force);
    assert!((w.force[0] - w.force[2]).abs() < 1e-3, "{:?}", w.force);
    assert!(w.force[0] > 0.0 && w.force[1] == 0.0);
}

// AC: MP-08.2
#[test]
fn the_torque_follows_tilt_spin_and_heading() {
    let tilted = PartState {
        rotation: about(DVec3::X, 0.2),
        ..pelvis()
    };
    let w = wrench(&settings(), &goal(), &tilted);
    assert!(near(w.torque, [-10.0, 0.0, 0.0]), "{:?}", w.torque);

    let spinning = PartState {
        angular_velocity: [0.0, -2.0, 0.0],
        ..pelvis()
    };
    let goal_spin = RootState {
        angular_velocity: [0.0, 0.0, 0.0],
        ..goal()
    };
    let w = wrench(&settings(), &goal_spin, &spinning);
    assert!(near(w.torque, [0.0, 10.0, 0.0]), "{:?}", w.torque);

    let turned = RootState {
        rotation: about(DVec3::Y, 0.2),
        ..goal()
    };
    let w = wrench(&settings(), &turned, &pelvis());
    assert!(near(w.torque, [0.0, 10.0, 0.0]), "{:?}", w.torque);
}

// AC: MP-08.2
#[test]
fn the_torque_takes_the_short_way_round() {
    let short = RootState {
        rotation: about(DVec3::Y, 3.1),
        ..goal()
    };
    let w = wrench(&settings(), &short, &pelvis());
    assert!(near(w.torque, [0.0, 155.0, 0.0]), "{:?}", w.torque);

    let long = RootState {
        rotation: about(DVec3::Y, 3.2),
        ..goal()
    };
    let w = wrench(&settings(), &long, &pelvis());
    let expected = -50.0 * (std::f32::consts::TAU - 3.2);
    assert!(near(w.torque, [0.0, expected, 0.0]), "{:?}", w.torque);
}

// AC: MP-08.2
#[test]
fn a_negated_quaternion_gives_the_same_torque() {
    let tilted = about(DVec3::new(1.0, 0.0, 1.0).normalize(), 0.7);
    let negated = tilted.map(|x| -x);
    let a = wrench(
        &settings(),
        &goal(),
        &PartState {
            rotation: tilted,
            ..pelvis()
        },
    );
    let b = wrench(
        &settings(),
        &goal(),
        &PartState {
            rotation: negated,
            ..pelvis()
        },
    );
    assert!(length(a.torque) > 1.0);
    assert!(near(a.torque, b.torque), "{:?} {:?}", a.torque, b.torque);
}

fn strong() -> (RootState, PartState) {
    let goal = RootState {
        position: [0.3, 1.0, 0.4],
        rotation: about(DVec3::Y, 0.5),
        velocity: [1.0, 0.0, 0.0],
        angular_velocity: [0.0; 3],
    };
    let pelvis = PartState {
        position: [0.0, 0.8, 0.0],
        ..pelvis()
    };
    (goal, pelvis)
}

// AC: MP-08.2
#[test]
fn each_limit_acts_on_its_own_part_only() {
    let (goal, pelvis) = strong();
    let free = wrench(&settings(), &goal, &pelvis);
    assert!(free.force[1] > 100.0 && free.force[0] > 20.0 && free.torque[1] > 10.0);

    let up = wrench(
        &HelperSettings {
            max_up_force: 5.0,
            ..settings()
        },
        &goal,
        &pelvis,
    );
    assert!((up.force[1] - 5.0).abs() < 1e-4);
    assert_eq!(up.force[0].to_bits(), free.force[0].to_bits());
    assert_eq!(up.force[2].to_bits(), free.force[2].to_bits());
    assert_eq!(up.torque.map(f32::to_bits), free.torque.map(f32::to_bits));

    let side = wrench(
        &HelperSettings {
            max_side_force: 5.0,
            ..settings()
        },
        &goal,
        &pelvis,
    );
    let sideways = [side.force[0], 0.0, side.force[2]];
    assert!((length(sideways) - 5.0).abs() < 1e-4);
    assert_eq!(side.force[1].to_bits(), free.force[1].to_bits());
    assert_eq!(side.torque.map(f32::to_bits), free.torque.map(f32::to_bits));

    let torque = wrench(
        &HelperSettings {
            max_upright_torque: 5.0,
            ..settings()
        },
        &goal,
        &pelvis,
    );
    assert!((length(torque.torque) - 5.0).abs() < 1e-4);
    assert_eq!(torque.force.map(f32::to_bits), free.force.map(f32::to_bits));
}

// AC: MP-08.2
#[test]
fn a_limit_of_zero_switches_its_part_off() {
    let (goal, pelvis) = strong();
    let free = wrench(&settings(), &goal, &pelvis);

    let up = wrench(
        &HelperSettings {
            max_up_force: 0.0,
            ..settings()
        },
        &goal,
        &pelvis,
    );
    assert_eq!(up.force[1], 0.0);
    assert_eq!(up.force[0].to_bits(), free.force[0].to_bits());

    let side = wrench(
        &HelperSettings {
            max_side_force: 0.0,
            ..settings()
        },
        &goal,
        &pelvis,
    );
    assert_eq!((side.force[0], side.force[2]), (0.0, 0.0));
    assert_eq!(side.force[1].to_bits(), free.force[1].to_bits());

    let torque = wrench(
        &HelperSettings {
            max_upright_torque: 0.0,
            ..settings()
        },
        &goal,
        &pelvis,
    );
    assert_eq!(torque.torque, [0.0; 3]);
    assert_eq!(torque.force.map(f32::to_bits), free.force.map(f32::to_bits));
}

// AC: MP-08.2
#[test]
fn the_wrench_is_in_world_axes_when_the_goal_and_body_are_turned() {
    let quarter = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2);
    let goal = RootState {
        position: [0.3, 1.0, 0.4],
        rotation: array(quarter),
        velocity: [1.0, 0.0, 0.0],
        angular_velocity: [0.0; 3],
    };
    // The body is tilted 0.2 rad about its own X, which is the world's -Z.
    let tilt = about_y(0.0) * exp(DVec3::X * 0.2);
    let pelvis = PartState {
        rotation: array(quarter * tilt),
        ..pelvis()
    };
    let w = wrench(&settings(), &goal, &pelvis);
    assert!(near(w.force, [80.0, 0.0, 80.0]), "{:?}", w.force);
    assert!(near(w.torque, [0.0, 0.0, 10.0]), "{:?}", w.torque);
}

// AC: MP-08.2
#[test]
fn a_pelvis_that_is_not_finite_gives_zeros() {
    let zeros = HelperWrench {
        force: [0.0; 3],
        torque: [0.0; 3],
    };
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for value in bad {
        for slot in 0..13 {
            let mut p = pelvis();
            let (group, index) = match slot {
                0..=2 => (&mut p.position[..], slot),
                3..=5 => (&mut p.velocity[..], slot - 3),
                6..=8 => (&mut p.angular_velocity[..], slot - 6),
                _ => (&mut p.rotation[..], slot - 9),
            };
            group[index] = value;
            let w = wrench(&settings(), &goal(), &p);
            assert_eq!(w, zeros, "slot {slot} = {value}");
        }
    }
}
