use std::f32::consts::{FRAC_PI_2, PI};

use super::*;
use crate::body::{Axis, JointAxis, Limits, Motor};

fn joint(axes: &[Axis], frame: Option<[f32; 4]>) -> Joint {
    Joint {
        name: "j".to_owned(),
        parent: "a".to_owned(),
        child: "b".to_owned(),
        anchor: [0.0; 3],
        frame,
        axes: axes
            .iter()
            .map(|&axis| JointAxis {
                axis,
                limits: Limits {
                    min: -1.0,
                    max: 1.0,
                },
                motor: Motor {
                    stiffness: 1.0,
                    damping: 1.0,
                    max_torque: 1.0,
                },
            })
            .collect(),
    }
}

/// A turn of `angle` radians about the unit axis `(x, y, z)`.
fn turn(axis: [f32; 3], angle: f32) -> [f32; 4] {
    let (s, c) = (angle / 2.0).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

fn assert_close(got: &[f32], want: &[f32], tolerance: f32) {
    assert_eq!(got.len(), want.len(), "{got:?} against {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= tolerance, "{got:?} against {want:?}");
    }
}

// AC: MP-01.1
#[test]
fn one_axis_is_the_plain_hinge_angle() {
    let j = joint(&[Axis::X], None);
    assert_close(&joint_angles(turn([1.0, 0.0, 0.0], 0.7), &j), &[0.7], 1e-6);
    assert_close(
        &joint_angles(turn([1.0, 0.0, 0.0], -0.7), &j),
        &[-0.7],
        1e-6,
    );
}

// AC: MP-01.1
#[test]
fn a_quarter_turn_and_a_half_turn_are_found() {
    let j = joint(&[Axis::X], None);
    assert_close(
        &joint_angles(turn([1.0, 0.0, 0.0], FRAC_PI_2), &j),
        &[FRAC_PI_2],
        1e-6,
    );
    assert_close(
        &joint_angles(turn([1.0, 0.0, 0.0], -FRAC_PI_2), &j),
        &[-FRAC_PI_2],
        1e-6,
    );
    // At π the quaternion is (1, 0, 0, 0) or its negative: the sign is free.
    let half = joint_angles([1.0, 0.0, 0.0, 0.0], &j);
    assert!((half[0].abs() - PI).abs() < 1e-6, "{half:?}");
}

// AC: MP-01.1
#[test]
fn two_axes_give_twice_the_arc_sine_of_their_parts() {
    let j = joint(&[Axis::X, Axis::Y], None);
    let w = (1.0_f32 - 0.09 - 0.16).sqrt();
    let got = joint_angles([0.3, 0.4, 0.0, w], &j);
    assert_close(&got, &[2.0 * 0.3_f32.asin(), 2.0 * 0.4_f32.asin()], 1e-6);
}

// AC: MP-01.1
#[test]
fn angles_follow_the_order_of_the_axes_in_the_file() {
    let j = joint(&[Axis::Z, Axis::X], None);
    let w = (1.0_f32 - 0.09 - 0.16).sqrt();
    let got = joint_angles([0.3, 0.0, 0.4, w], &j);
    assert_close(&got, &[2.0 * 0.4_f32.asin(), 2.0 * 0.3_f32.asin()], 1e-6);
}

// AC: MP-01.1
#[test]
fn a_frame_that_turns_x_to_y_moves_the_angle_to_the_other_axis() {
    // A quarter turn about Z takes the joint's X to the world's Y.
    let frame = turn([0.0, 0.0, 1.0], FRAC_PI_2);
    let j = joint(&[Axis::X], Some(frame));
    let r = turn([0.0, 1.0, 0.0], 0.6);
    assert_close(&joint_angles(r, &j), &[0.6], 1e-6);
    let back = rotation_from_angles(&[0.6], &j);
    assert_close(&back, &r, 1e-6);
}

// AC: MP-01.1
#[test]
fn a_rotation_and_its_negative_give_the_same_angles() {
    let j = joint(
        &[Axis::X, Axis::Y, Axis::Z],
        Some(turn([0.0, 0.0, 1.0], 0.4)),
    );
    let r = turn([0.6, 0.0, 0.8], 0.9);
    let negative = r.map(|p| -p);
    assert_close(&joint_angles(r, &j), &joint_angles(negative, &j), 1e-6);
}

// AC: MP-01.1
#[test]
fn a_twist_on_a_locked_axis_is_dropped_and_the_rest_scaled() {
    let j = joint(&[Axis::X], None);
    let w = (1.0_f32 - 0.09 - 0.16).sqrt();
    let got = joint_angles([0.3, 0.0, 0.4, w], &j);
    let scaled = 0.3 / (0.09_f32 + w * w).sqrt();
    assert_close(&got, &[2.0 * scaled.asin()], 1e-6);
}

// AC: MP-01.1
#[test]
fn nothing_reachable_gives_zeros() {
    let j = joint(&[Axis::X, Axis::Y], None);
    assert_close(&joint_angles([0.0, 0.0, 1.0, 0.0], &j), &[0.0, 0.0], 1e-6);
    assert_close(
        &joint_angles(turn([0.0, 0.0, 1.0], 0.5), &j),
        &[0.0, 0.0],
        1e-6,
    );
}

// AC: MP-01.1
#[test]
fn three_angles_that_fit_no_rotation_give_a_unit_quaternion() {
    let j = joint(&[Axis::X, Axis::Y, Axis::Z], None);
    let q = rotation_from_angles(&[2.5, 2.5, 2.5], &j);
    let length: f32 = q.iter().map(|p| p * p).sum::<f32>().sqrt();
    assert!(q.iter().all(|p| p.is_finite()));
    assert!((length - 1.0).abs() < 1e-6, "{q:?}");
    assert!(q[3] >= 0.0);
    // The three parts are equal, as the angles were.
    assert_close(&q[..1], &q[1..2], 1e-6);
    assert_close(&q[..1], &q[2..3], 1e-6);
}

// AC: MP-01.1
#[test]
fn missing_angles_are_zero_and_extra_ones_are_ignored() {
    let j = joint(&[Axis::X, Axis::Y], None);
    assert_close(
        &rotation_from_angles(&[0.5], &j),
        &rotation_from_angles(&[0.5, 0.0], &j),
        0.0,
    );
    assert_close(
        &rotation_from_angles(&[0.5, 0.2, 9.0], &j),
        &rotation_from_angles(&[0.5, 0.2], &j),
        0.0,
    );
    assert_close(&rotation_from_angles(&[], &j), &IDENTITY, 0.0);
}

// AC: MP-01.1
#[test]
fn angles_to_rotation_and_back_is_the_identity_for_reachable_angles() {
    let frames = [
        None,
        Some(turn([0.0, 0.0, 1.0], FRAC_PI_2)),
        Some(turn([0.6, 0.0, 0.8], 1.1)),
    ];
    let sets: [(&[Axis], &[f32]); 4] = [
        (&[Axis::X], &[1.2]),
        (&[Axis::X, Axis::Y], &[0.9, -0.8]),
        (&[Axis::Z, Axis::X], &[-0.4, 1.0]),
        (&[Axis::X, Axis::Y, Axis::Z], &[0.4, -0.5, 0.3]),
    ];
    for frame in frames {
        for (axes, angles) in sets {
            let j = joint(axes, frame);
            let r = rotation_from_angles(angles, &j);
            assert_close(&joint_angles(r, &j), angles, 1e-4);
        }
    }
}

const NOT_FINITE: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

// AC: MP-01.1
#[test]
fn a_rotation_that_is_not_finite_gives_nan_angles_for_every_axis() {
    let frames = [None, Some(turn([0.0, 0.0, 1.0], FRAC_PI_2))];
    let axes: [&[Axis]; 3] = [&[Axis::X], &[Axis::X, Axis::Y], &[Axis::Y]];
    for frame in frames {
        for locked in axes {
            let j = joint(locked, frame);
            for bad in NOT_FINITE {
                for place in 0..4 {
                    let mut r = [0.0, 0.0, 0.0, 1.0];
                    r[place] = bad;
                    let got = joint_angles(r, &j);
                    assert_eq!(got.len(), j.axes.len());
                    assert!(got.iter().all(|a| a.is_nan()), "{r:?} gave {got:?}");
                }
            }
        }
    }
}

// AC: MP-01.1
#[test]
fn a_rotation_of_length_zero_still_gives_zero_angles() {
    let j = joint(&[Axis::X, Axis::Y], None);
    assert_close(&joint_angles([0.0; 4], &j), &[0.0, 0.0], 0.0);
}

// AC: MP-01.1
#[test]
fn an_angle_that_is_not_finite_gives_a_quaternion_of_nan() {
    let frames = [None, Some(turn([0.0, 0.0, 1.0], FRAC_PI_2))];
    for frame in frames {
        let j = joint(&[Axis::X, Axis::Z], frame);
        for bad in NOT_FINITE {
            for angles in [[bad, 0.2], [0.2, bad], [bad, bad]] {
                let q = rotation_from_angles(&angles, &j);
                assert!(q.iter().all(|p| p.is_nan()), "{angles:?} gave {q:?}");
            }
        }
    }
}

// AC: MP-01.1
#[test]
fn an_angle_that_no_axis_uses_cannot_spoil_the_rotation() {
    let j = joint(&[Axis::X], None);
    for bad in NOT_FINITE {
        let q = rotation_from_angles(&[0.5, bad], &j);
        assert_close(&q, &rotation_from_angles(&[0.5], &j), 0.0);
    }
    // A joint with locked axes only reads the angles of its own axes.
    let j = joint(&[Axis::Y], None);
    assert!(
        rotation_from_angles(&[f32::NAN], &j)
            .iter()
            .all(|p| p.is_nan())
    );
}

// AC: MP-03.2
#[test]
fn a_reachable_rotation_is_kept() {
    let ball = joint(&[Axis::X, Axis::Y, Axis::Z], None);
    let r = turn([0.6, 0.0, 0.8], 2.5);
    assert_close(&reachable_rotation(r, &ball), &r, 1e-6);
    // The same rotation with the other sign comes back with `w ≥ 0`.
    assert_close(&reachable_rotation(r.map(|p| -p), &ball), &r, 1e-6);
}

// AC: MP-03.2
#[test]
fn a_reachable_rotation_drops_the_locked_axes_and_keeps_the_angles() {
    let frame = turn([0.0, 0.6, 0.8], 0.9);
    for frame in [None, Some(frame)] {
        for axes in [&[Axis::Y][..], &[Axis::Z, Axis::X]] {
            let j = joint(axes, frame);
            let r = turn([0.48, 0.6, 0.64], 1.7);
            let reached = reachable_rotation(r, &j);
            let angles = joint_angles(r, &j);
            assert_close(&joint_angles(reached, &j), &angles, 1e-5);
            assert_close(&reached, &rotation_from_angles(&angles, &j), 1e-5);
            assert_close(&reachable_rotation(reached, &j), &reached, 1e-6);
        }
    }
}

// AC: MP-03.2
#[test]
fn a_rotation_with_nothing_reachable_becomes_the_identity() {
    let j = joint(&[Axis::Y], None);
    assert_close(
        &reachable_rotation([1.0, 0.0, 0.0, 0.0], &j),
        &IDENTITY,
        0.0,
    );
}

// AC: MP-03.2
#[test]
fn a_rotation_that_is_not_finite_has_no_reachable_one() {
    let j = joint(&[Axis::Y], None);
    for bad in [f32::NAN, f32::INFINITY] {
        // Also on a locked axis.
        let got = reachable_rotation([bad, 0.0, 0.0, 1.0], &j);
        assert!(got.iter().all(|p| p.is_nan()), "{got:?}");
    }
}
