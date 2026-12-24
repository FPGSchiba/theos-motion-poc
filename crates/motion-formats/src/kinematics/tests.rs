use std::f32::consts::FRAC_1_SQRT_2;

use super::*;
use crate::body;
use crate::quaternion::{IDENTITY, conjugate};

/// The synthetic doll of the contract: pelvis, chest, head, arm, hand; spine, neck, shoulder, wrist.
fn doll() -> Body {
    body::load(include_str!(
        "../../../../docs/contracts/examples/doll.body.ron"
    ))
    .unwrap()
}

const QUARTER_Y: [f32; 4] = [0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2];
const QUARTER_Z: [f32; 4] = [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2];

fn assert_close(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-5, "{got:?} against {want:?}");
    }
}

// AC: MP-03.5
#[test]
fn without_rotations_the_parts_are_in_the_rest_pose() {
    let doll = doll();
    let poses = part_poses(&doll, doll.parts[0].position, IDENTITY, &[IDENTITY; 4]).unwrap();
    assert_eq!(poses.len(), doll.parts.len());
    for (pose, part) in poses.iter().zip(&doll.parts) {
        assert_close(&pose.position, &part.position);
        assert_close(&pose.rotation, &IDENTITY);
    }
}

// AC: MP-03.5
#[test]
fn a_turned_and_moved_root_carries_every_part() {
    let doll = doll();
    let poses = part_poses(&doll, [1.0, 2.0, 3.0], QUARTER_Y, &[IDENTITY; 4]).unwrap();
    // The hand is 0.71 along +X and 0.5 above the pelvis; a quarter turn about Y takes +X to -Z.
    assert_close(&poses[4].position, &[1.0, 2.5, 3.0 - 0.71]);
    assert_close(&poses[4].rotation, &QUARTER_Y);
}

// AC: MP-03.5
#[test]
fn a_bent_joint_turns_what_hangs_on_it_about_its_anchor() {
    let doll = doll();
    let rotations = [IDENTITY, IDENTITY, QUARTER_Z, IDENTITY];
    let poses = part_poses(&doll, doll.parts[0].position, IDENTITY, &rotations).unwrap();
    // The shoulder is at (0.25, 0.6, 0); a quarter turn about Z takes +X to +Y. The rotation is the
    // `r` of the contract, so the joint's own `frame` plays no part.
    assert_close(&poses[3].position, &[0.25, 0.6 + 0.2, 0.0]);
    assert_close(&poses[4].position, &[0.25, 0.6 + 0.46, 0.0]);
    assert_close(&poses[4].rotation, &QUARTER_Z);
    assert_close(&poses[2].position, &doll.parts[2].position);
}

// AC: MP-03.5
#[test]
fn both_sides_of_a_joint_agree_on_its_anchor_and_its_rotation() {
    let doll = doll();
    let rotations = [
        normalise([0.1, -0.2, 0.3, 0.9]),
        normalise([-0.4, 0.1, 0.0, 0.8]),
        normalise([0.5, 0.2, -0.6, -0.3]),
        normalise([0.0, 0.7, 0.1, 0.2]),
    ];
    let root = normalise([0.3, 0.3, -0.1, 0.7]);
    let poses = part_poses(&doll, [0.4, 1.0, -2.0], root, &rotations).unwrap();
    for (joint, want) in doll.joints.iter().zip(rotations) {
        let parent = doll.part_index(&joint.parent).unwrap();
        let child = doll.part_index(&joint.child).unwrap();
        let anchor = |i: usize| {
            let arm = subtract(joint.anchor, doll.parts[i].position);
            add(poses[i].position, rotate(poses[i].rotation, arm))
        };
        assert_close(&anchor(parent), &anchor(child));
        let got = multiply(conjugate(poses[parent].rotation), poses[child].rotation);
        let sign = if got[3] * want[3] < 0.0 { -1.0 } else { 1.0 };
        assert_close(&got.map(|p| p * sign), &want);
    }
}

// AC: MP-03.5
#[test]
fn joints_may_be_listed_with_a_child_before_its_parent() {
    let doll = doll();
    let rotations = [QUARTER_Y, IDENTITY, QUARTER_Z, QUARTER_Y];
    let want = part_poses(&doll, [0.0; 3], IDENTITY, &rotations).unwrap();
    let mut reversed = doll.clone();
    reversed.joints.reverse();
    let mut rotations = rotations;
    rotations.reverse();
    let got = part_poses(&reversed, [0.0; 3], IDENTITY, &rotations).unwrap();
    assert_eq!(got, want);
}

// AC: MP-03.5
#[test]
fn nan_reaches_the_parts_below_the_joint_and_no_others() {
    let doll = doll();
    let bad = [0.0, f32::NAN, 0.0, 1.0];
    let poses = part_poses(
        &doll,
        [0.0; 3],
        IDENTITY,
        &[IDENTITY, IDENTITY, bad, IDENTITY],
    );
    let poses = poses.unwrap();
    for (index, pose) in poses.iter().enumerate() {
        let below = index >= 3;
        assert_eq!(pose.position.iter().all(|p| p.is_nan()), below, "{index}");
        assert_eq!(pose.rotation.iter().all(|p| p.is_nan()), below, "{index}");
    }
}

// AC: MP-03.5
#[test]
fn a_wrong_number_of_rotations_is_an_error() {
    let doll = doll();
    for got in [0, 3, 5] {
        assert_eq!(
            part_poses(&doll, [0.0; 3], IDENTITY, &vec![IDENTITY; got]),
            Err(KinematicsError::RotationCount { expected: 4, got })
        );
    }
}

// AC: MP-03.5
#[test]
fn a_body_that_is_no_tree_is_an_error_and_never_a_loop() {
    let place = |body: &Body| part_poses(body, [0.0; 3], IDENTITY, &[IDENTITY; 4]);
    let mut without_pelvis = doll();
    without_pelvis.parts[0].roles = None;
    let mut cycle = doll();
    cycle.joints[3].child = "pelvis".to_owned();
    let mut detached = doll();
    detached.joints[3].parent = "hand".to_owned();
    let mut unknown_child = doll();
    unknown_child.joints[1].child = "tail".to_owned();
    for body in [without_pelvis, cycle, detached, unknown_child] {
        assert_eq!(place(&body), Err(KinematicsError::NotATree));
    }
}
