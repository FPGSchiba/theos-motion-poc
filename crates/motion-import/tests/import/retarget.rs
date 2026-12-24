//! Retargeting a raw clip to the stand-in body.

use glam::{DQuat, DVec3};
use motion_clips::rotation::{exp, quat, vec3};
use motion_formats::body::Body;
use motion_formats::clip::{Clip, check_with_body, validate};
use motion_formats::kinematics::part_poses;
use motion_import::retarget::{RetargetError, Retargeted, retarget};

use crate::rig::{Rig, Target, difference, footless, standin};

const FRAMES: usize = 4;

fn run(rig: &Rig, target: &Target, ankle_height: f64) -> (Clip, Retargeted) {
    let clip = rig.clip(target);
    let result = retarget(&clip, &rig.map(ankle_height), &rig.body).expect("retargets");
    (clip, result)
}

fn assert_target(body: &Body, result: &Retargeted, target: &Target, tolerance: f64) {
    validate(&result.clip).expect("valid");
    check_with_body(&result.clip, body).expect("fits the body");
    for frame in 0..target.positions.len() {
        let place = vec3(result.clip.root.positions[frame]);
        assert!(
            (place - target.positions[frame]).length() < tolerance,
            "frame {frame}: {place:?} is not {:?}",
            target.positions[frame]
        );
        let root = quat(result.clip.root.rotations[frame]);
        assert!(
            difference(root, target.rotations[frame]) < tolerance,
            "root {frame}"
        );
    }
    for (j, joint) in body.joints.iter().enumerate() {
        let track = result
            .clip
            .joints
            .iter()
            .find(|t| t.joint == joint.child)
            .expect("a track per joint");
        for frame in 0..target.positions.len() {
            let got = quat(track.rotations[frame]);
            assert!(
                difference(got, target.joints[frame][j]) < tolerance,
                "{} in frame {frame}: {got:?} is not {:?}",
                joint.name,
                target.joints[frame][j]
            );
        }
    }
}

// AC: MP-03.2
#[test]
fn the_same_axes_copy_the_local_rotations() {
    let rig = Rig::new(standin());
    let target = Target::moving(&rig.body, FRAMES);
    let (_, result) = run(&rig, &target, 0.08);
    assert_target(&rig.body, &result, &target, 1e-6);
    assert!(result.dropped.iter().all(|d| d.degrees < 1e-3));
}

fn turns(body: &Body) -> Vec<DQuat> {
    (0..body.parts.len())
        .map(|i| {
            #[expect(clippy::cast_precision_loss, reason = "tiny test numbers")]
            let i = i as f64;
            exp(DVec3::new(0.3 + 0.1 * i, -0.8 + 0.07 * i, 0.5 - 0.11 * i))
        })
        .collect()
}

// AC: MP-03.2
#[test]
fn a_bent_zero_pose_and_turned_axes_give_the_same_clip() {
    let rig = Rig::new(standin());
    let rig = rig.clone().turned(turns(&rig.body));
    let target = Target::moving(&rig.body, FRAMES);
    let (_, result) = run(&rig, &target, 0.08);
    assert_target(&rig.body, &result, &target, 1e-4);
}

// AC: MP-03.2
#[test]
fn a_collarbone_between_chest_and_arm_is_folded_into_the_shoulder() {
    let rig = Rig::new(standin()).with_collars();
    let target = Target::moving(&rig.body, FRAMES);
    let (clip, result) = run(&rig, &target, 0.08);
    assert_eq!(clip.skeleton.len(), rig.body.parts.len() + 2);
    assert_eq!(result.clip.skeleton.len(), rig.body.parts.len());
    assert_target(&rig.body, &result, &target, 1e-4);
}

// AC: MP-03.2
#[test]
fn local_turns_of_half_a_turn_work() {
    let rig = Rig::new(standin());
    let half = |axis: DVec3| exp(axis * std::f64::consts::PI);
    let mut all = turns(&rig.body);
    all[0] = half(DVec3::Y);
    all[3] = half(DVec3::new(1.0, 0.0, 1.0).normalize());
    all[6] = half(DVec3::X);
    let rig = rig.clone().turned(all);
    let target = Target::moving(&rig.body, FRAMES)
        .with_joint(&rig.body, "left_shoulder", half(DVec3::Y))
        .with_joint(&rig.body, "right_hip", half(DVec3::Z));
    let (_, result) = run(&rig, &target, 0.08);
    assert_target(&rig.body, &result, &target, 1e-4);
}

// AC: MP-03.2
#[test]
fn a_hinge_loses_what_it_cannot_turn_and_says_so() {
    let rig = Rig::new(standin());
    let q = DQuat::from_rotation_y(0.8) * DQuat::from_rotation_x(0.5);
    let target = Target::at_rest(&rig.body, 2).with_joint(&rig.body, "left_elbow", q);
    let (_, result) = run(&rig, &target, 0.08);
    let at = rig
        .body
        .joints
        .iter()
        .position(|j| j.name == "left_elbow")
        .expect("joint");
    let track = result
        .clip
        .joints
        .iter()
        .find(|t| t.joint == "left_forearm")
        .expect("track");
    let got = quat(track.rotations[1]);
    assert!(got.x.abs() < 1e-6 && got.z.abs() < 1e-6, "{got:?}");
    let kept = (q.y * q.y + q.w * q.w).sqrt();
    let expected = (2.0 * kept.acos()).to_degrees();
    assert!(expected > 5.0);
    assert_eq!(result.dropped.len(), rig.body.joints.len());
    assert_eq!(result.dropped[at].joint, "left_elbow");
    assert!(
        (result.dropped[at].degrees - expected).abs() < 1e-3,
        "{:?}",
        result.dropped[at]
    );
    for (j, drop) in result.dropped.iter().enumerate() {
        assert!(j == at || drop.degrees < 1e-3, "{drop:?}");
    }
}

// AC: MP-03.2
#[test]
fn longer_source_legs_scale_the_root_motion_down() {
    let rig = Rig::new(standin()).sized(2.0);
    let target = Target::moving(&rig.body, FRAMES);
    let (clip, result) = run(&rig, &target, 0.16);
    let moved = vec3(clip.root.positions[3]) - vec3(clip.root.positions[0]);
    let ours = vec3(result.clip.root.positions[3]) - vec3(result.clip.root.positions[0]);
    assert!((moved * 0.5 - ours).length() < 1e-5, "{moved:?} {ours:?}");
    assert_target(&rig.body, &result, &target, 1e-5);
}

// AC: MP-03.2
#[test]
fn standing_at_ankle_height_puts_the_ankle_at_the_rest_height() {
    let size = 1.5;
    let source_ankle = 0.1;
    let rig = Rig::new(standin())
        .sized(size)
        .lifted(source_ankle - size * 0.08);
    let target = Target::at_rest(&rig.body, 2);
    let (_, result) = run(&rig, &target, source_ankle);
    let clip = &result.clip;
    let joints: Vec<[f32; 4]> = rig
        .body
        .joints
        .iter()
        .map(|j| {
            clip.joints
                .iter()
                .find(|t| t.joint == j.child)
                .expect("track")
                .rotations[0]
        })
        .collect();
    let poses = part_poses(
        &rig.body,
        clip.root.positions[0],
        clip.root.rotations[0],
        &joints,
    )
    .expect("poses");
    for side in ["left", "right"] {
        let joint = rig
            .body
            .joints
            .iter()
            .find(|j| j.name == format!("{side}_ankle"))
            .expect("ankle");
        let foot = rig.body.part_index(&joint.child).expect("foot");
        let rest = rig.body.parts[foot].position;
        let height = poses[foot].position[1] - (rest[1] - joint.anchor[1]);
        assert!((height - joint.anchor[1]).abs() < 1e-3, "{side}: {height}");
    }
}

// AC: MP-03.2
#[test]
fn the_hip_centre_follows_the_source_when_the_pelvis_tilts() {
    let rig = Rig::new(standin()).root_from_pelvis(DVec3::new(0.0, -0.07, 0.03));
    let mut target = Target::at_rest(&rig.body, 3);
    target.rotations = vec![exp(DVec3::new(0.35, 0.0, 0.1)); 3];
    target.positions = vec![DVec3::new(0.2, 0.95, -0.1); 3];
    let (clip, result) = run(&rig, &target, 0.08);
    assert!((vec3(clip.root.positions[0]) - target.positions[0]).length() > 0.01);
    assert_target(&rig.body, &result, &target, 1e-5);
}

// AC: MP-03.2
#[test]
fn a_body_without_feet_has_no_legs() {
    let rig = Rig::new(footless());
    let clip = rig.clip(&Target::at_rest(&rig.body, 2));
    let result = retarget(&clip, &rig.map(0.08), &rig.body);
    assert!(matches!(result, Err(RetargetError::NoLegs)), "{result:?}");
}

// AC: MP-03.2
#[test]
fn the_root_scale_is_the_mean_leg_length_ratio_of_single_bones() {
    // The thigh of a leg is the distance from the hip bone to the knee bone, which is the offset
    // of the shin bone; the shin of a leg is the offset of the foot bone. The body has 0.42 and
    // 0.43 m. Left 0.42 * 2.5 + 0.43 * 1.5, right 0.42 * 2.0 + 0.43 * 2.0; the hips stay.
    let rig = Rig::new(standin()).with_bone_scales(&[
        ("left_shin", 2.5),
        ("left_foot", 1.5),
        ("right_shin", 2.0),
        ("right_foot", 2.0),
    ]);
    let left = 0.42 * 2.5 + 0.43 * 1.5;
    let right = 0.42 * 2.0 + 0.43 * 2.0;
    let ratio = 0.85 / f64::midpoint(left, right);
    let mut target = Target::at_rest(&rig.body, FRAMES);
    for (f, place) in target.positions.iter_mut().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "tiny test numbers")]
        let f = f as f64;
        *place += DVec3::new(0.3 * f, 0.0, 0.1 * f);
    }
    let (clip, result) = run(&rig, &target, 0.08);
    let moved = vec3(clip.root.positions[3]) - vec3(clip.root.positions[0]);
    let ours = vec3(result.clip.root.positions[3]) - vec3(result.clip.root.positions[0]);
    assert!(
        (moved * ratio - ours).length() < 1e-5,
        "{moved:?} {ours:?} {ratio}"
    );
}
