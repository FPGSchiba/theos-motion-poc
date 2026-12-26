//! The "lost" rule of `imitation` (spec §5.2): each limit just inside and just outside.

use motion_clips::rotation::{about_y, array};
use motion_formats::episode::PartState;
use motion_tasks::imitation::lost::is_lost;
use motion_tasks::imitation::settings::LostLimits;

const LIMITS: LostLimits = LostLimits {
    distance: 1.0,
    below: 0.30,
    angle: 1.0,
};

fn at(position: [f32; 3], turn: f64) -> PartState {
    PartState {
        position,
        rotation: array(about_y(turn)),
        velocity: [0.0; 3],
        angular_velocity: [0.0; 3],
    }
}

fn clip() -> PartState {
    at([2.0, 1.0, -3.0], 0.0)
}

// AC: MP-10.1
#[test]
fn a_doll_on_the_clip_is_not_lost() {
    assert!(!is_lost(&LIMITS, &clip(), &clip()));
}

// AC: MP-10.1
#[test]
fn the_distance_is_horizontal_and_strictly_beyond_the_limit() {
    let doll = |dx: f32, dz: f32| at([2.0 + dx, 1.0, -3.0 + dz], 0.0);
    assert!(!is_lost(&LIMITS, &doll(0.99, 0.0), &clip()));
    assert!(is_lost(&LIMITS, &doll(1.01, 0.0), &clip()));
    // Along both axes: 0.6, 0.8 is 1.0 (not beyond), 0.7, 0.8 is beyond.
    assert!(!is_lost(&LIMITS, &doll(0.6, 0.8), &clip()));
    assert!(is_lost(&LIMITS, &doll(0.7, 0.8), &clip()));
    assert!(is_lost(&LIMITS, &doll(-0.7, -0.8), &clip()));
}

// AC: MP-10.1
#[test]
fn below_counts_only_downward_and_a_doll_above_is_not_lost() {
    let doll = |dy: f32| at([2.0, 1.0 + dy, -3.0], 0.0);
    assert!(!is_lost(&LIMITS, &doll(-0.29), &clip()));
    assert!(is_lost(&LIMITS, &doll(-0.31), &clip()));
    assert!(!is_lost(&LIMITS, &doll(1.0), &clip()));
    assert!(!is_lost(&LIMITS, &doll(50.0), &clip()));
}

// AC: MP-10.1
#[test]
fn the_angle_counts_for_both_directions_and_both_signs_of_the_quaternion() {
    for sign in [1.0_f32, -1.0] {
        for (turn, lost) in [(0.99, false), (1.01, true), (-0.99, false), (-1.01, true)] {
            let mut doll = at([2.0, 1.0, -3.0], turn);
            for part in &mut doll.rotation {
                *part *= sign;
            }
            assert_eq!(is_lost(&LIMITS, &doll, &clip()), lost, "{turn} {sign}");
        }
    }
}

// AC: MP-10.1
#[test]
fn numbers_that_are_not_finite_do_not_panic() {
    let broken = at([f32::NAN, f32::INFINITY, 0.0], f64::NAN);
    let _ = is_lost(&LIMITS, &broken, &clip());
    let _ = is_lost(&LIMITS, &clip(), &broken);
}
