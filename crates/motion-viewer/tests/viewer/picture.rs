//! What a picture shows: the ghost, the scale of the arrows, the time. Synthetic doll.

use motion_formats::angles::joint_angles;
use motion_formats::body::Joint;
use motion_formats::episode::{Contact, ContactOther, Header, PartState, Target};
use motion_formats::kinematics::part_poses;
use motion_viewer::picture::{Painter, Pose};

use crate::support::{
    DOLL_MASS, IDENTITY, child_first_header, close, doll_header, paint, rest_step,
};

const G: f32 = 9.81;

fn multiply(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn unit(q: [f32; 4]) -> [f32; 4] {
    let length = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    q.map(|v| v / length)
}

/// The rotation `r` of a joint that turns by the local rotation `q`, seen from the joint's frame.
fn in_frame(joint: &Joint, q: [f32; 4]) -> [f32; 4] {
    let frame = joint.frame.map_or(IDENTITY, unit);
    let inverse = [-frame[0], -frame[1], -frame[2], frame[3]];
    multiply(frame, multiply(unit(q), inverse))
}

fn same_pose(pose: Pose, position: [f32; 3], rotation: [f32; 4], tolerance: f32) -> bool {
    let dot: f32 = pose.rotation.iter().zip(rotation).map(|(a, b)| a * b).sum();
    close(&pose.position, &position, tolerance) && (dot.abs() - 1.0).abs() <= tolerance
}

// AC: MP-04.2
#[test]
fn targets_of_zero_give_the_rest_pose() {
    let header = doll_header();
    let picture = paint(&header, &rest_step(&header, 0));
    assert_eq!(picture.ghost.len(), header.body.parts.len());
    for (ghost, part) in picture.ghost.iter().zip(&header.body.parts) {
        let ghost = ghost.expect("shown");
        assert!(
            same_pose(ghost, part.position, IDENTITY, 1e-5),
            "{}",
            part.name
        );
    }
}

// AC: MP-04.2
#[test]
fn targets_equal_to_the_pose_lay_the_ghost_on_the_body() {
    let header = doll_header();
    let joints = &header.body.joints;
    // One local rotation per joint in the order of the joints: spine (X, Y, Z), neck (X),
    // shoulder (X, Z of its frame) and wrist (Y).
    let locals = [
        [0.10, 0.15, -0.05, 0.98],
        [0.20, 0.0, 0.0, 0.98],
        [0.20, 0.0, 0.10, 0.97],
        [0.0, -0.30, 0.0, 0.95],
    ];
    let rotations: Vec<[f32; 4]> = joints
        .iter()
        .zip(locals)
        .map(|(j, q)| in_frame(j, q))
        .collect();
    let mut targets = Vec::new();
    for (joint, rotation) in joints.iter().zip(&rotations) {
        for angle in joint_angles(*rotation, joint) {
            targets.push(Target {
                angle,
                velocity: 0.0,
            });
        }
    }
    let root = ([1.0, 0.5, -2.0], unit([0.1, 0.4, -0.2, 0.9]));
    let poses = part_poses(&header.body, root.0, root.1, &rotations).expect("a tree");
    let mut step = rest_step(&header, 7);
    step.parts = poses
        .iter()
        .map(|p| PartState {
            position: p.position,
            rotation: p.rotation,
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        })
        .collect();
    step.targets = targets;
    let picture = paint(&header, &step);
    for (index, pose) in poses.iter().enumerate() {
        let ghost = picture.ghost[index].expect("shown");
        assert!(
            same_pose(ghost, pose.position, pose.rotation, 1e-4),
            "part {index}"
        );
        let body = picture.body[index].expect("shown");
        assert!(
            same_pose(body, pose.position, pose.rotation, 1e-4),
            "part {index}"
        );
    }
}

// AC: MP-04.2
#[test]
fn the_order_of_the_joints_does_not_change_a_bent_ghost() {
    // Every axis has an angle of its own, so a target given to another joint shows.
    let ghost_of = |header: &Header, angles: &[(&str, &[f32])]| {
        let mut step = rest_step(header, 0);
        step.targets = header
            .body
            .joints
            .iter()
            .flat_map(|joint| {
                let (_, angles) = angles
                    .iter()
                    .find(|(child, _)| *child == joint.child)
                    .expect("angles for every joint");
                assert_eq!(angles.len(), joint.axes.len());
                angles.iter().map(|&angle| Target {
                    angle,
                    velocity: 0.0,
                })
            })
            .collect();
        paint(header, &step).ghost
    };
    let angles: [(&str, &[f32]); 4] = [
        ("chest", &[0.10, 0.20, -0.15]),
        ("head", &[0.25]),
        ("arm", &[0.30, 0.12]),
        ("hand", &[-0.35]),
    ];
    let (doll, reordered) = (doll_header(), child_first_header());
    let expected = ghost_of(&doll, &angles);
    let ghost = ghost_of(&reordered, &angles);
    for (part, pose) in reordered.body.parts.iter().zip(ghost) {
        let index = doll.body.part_index(&part.name).expect("the part");
        let expected = expected[index].expect("shown");
        assert!(
            same_pose(
                pose.expect("shown"),
                expected.position,
                expected.rotation,
                1e-5
            ),
            "{}",
            part.name
        );
        let bent = !close(&expected.rotation, &IDENTITY, 1e-2);
        assert_eq!(bent, part.name != "pelvis", "{}", part.name);
    }
}

// AC: MP-04.2
#[test]
fn the_helper_arrow_is_one_metre_for_the_weight() {
    let header = doll_header();
    let mut step = rest_step(&header, 0);
    step.parts[0].position = [1.0, 2.0, 3.0];
    step.helper.force = [0.0, DOLL_MASS * G, 0.0];
    let picture = paint(&header, &step);
    let arrow = picture.helper.expect("a force");
    assert!(close(&arrow.origin, &[1.4, 2.0, 3.0], 1e-5), "{arrow:?}");
    assert!(close(&arrow.vector, &[0.0, 1.0, 0.0], 1e-4), "{arrow:?}");
    assert!((picture.helper_share.expect("gravity") - 1.0).abs() < 1e-4);
}

// AC: MP-04.2
#[test]
fn a_contact_arrow_has_the_same_scale() {
    let header = doll_header();
    let mut step = rest_step(&header, 0);
    step.contacts = vec![Contact {
        part: 1,
        other: ContactOther::Ground,
        point: [0.3, 0.0, -0.2],
        normal: [0.0, 1.0, 0.0],
        impulse: DOLL_MASS * G / 60.0,
    }];
    let picture = paint(&header, &step);
    let [arrow] = picture.contacts.as_slice() else {
        panic!("one contact, got {:?}", picture.contacts);
    };
    assert_eq!(arrow.origin, [0.3, 0.0, -0.2]);
    assert!(close(&arrow.vector, &[0.0, 1.0, 0.0], 1e-4), "{arrow:?}");
}

// AC: MP-04.2
#[test]
fn the_scale_follows_the_steps_per_second() {
    let mut header = doll_header();
    header.physics.steps_per_second = 30;
    let mut step = rest_step(&header, 59);
    step.contacts = vec![Contact {
        part: 0,
        other: ContactOther::Part(1),
        point: [0.0; 3],
        normal: [1.0, 0.0, 0.0],
        impulse: DOLL_MASS * G / 30.0,
    }];
    let picture = paint(&header, &step);
    assert!(close(&picture.contacts[0].vector, &[1.0, 0.0, 0.0], 1e-4));
    assert_eq!(picture.seconds, 2.0);
    assert_eq!(picture.step, 59);
}

// AC: MP-04.2
#[test]
fn the_time_of_a_step_is_its_end() {
    let header = doll_header();
    assert_eq!(paint(&header, &rest_step(&header, 0)).seconds, 1.0 / 60.0);
    assert_eq!(paint(&header, &rest_step(&header, 59)).seconds, 1.0);
}

// AC: MP-04.2
#[test]
fn the_start_is_at_time_zero_and_step_minus_one_without_ghost_and_arrows() {
    let header = doll_header();
    let mut painter = Painter::new(&header).expect("valid");
    let picture = painter.start();
    assert_eq!((picture.seconds, picture.step), (0.0, -1));
    assert_eq!(picture.body.len(), header.body.parts.len());
    assert!(picture.body.iter().all(Option::is_some));
    assert!(picture.ghost.iter().all(Option::is_none));
    assert_eq!((picture.helper, picture.contacts.len()), (None, 0));
    assert_eq!(picture.helper_share, None);
    assert_eq!(picture.follow, Some([0.0, 0.0, 0.0]));
    assert_eq!(picture.notes.len(), 0);
}

// AC: MP-04.2
#[test]
fn tiles_are_asked_for_at_the_start_and_come_once() {
    let header = doll_header();
    let mut painter = Painter::new(&header).expect("valid");
    assert_ne!(painter.start().tiles.len(), 0);
    let again = painter.step(&rest_step(&header, 0)).expect("fits");
    assert_eq!(again.tiles.len(), 0);
}

// AC: MP-04.2
#[test]
fn the_pelvis_is_the_part_with_the_role_and_not_the_first_part() {
    let header = child_first_header();
    assert_eq!(header.body.pelvis(), Some(2));
    let mut step = rest_step(&header, 0);
    step.parts[2].position = [4.0, 1.0, -6.0];
    step.helper.force = [0.0, 100.0, 0.0];
    let picture = paint(&header, &step);
    assert_eq!(picture.follow, Some([4.0, 0.0, -6.0]));
    assert!(close(
        &picture.helper.expect("a force").origin,
        &[4.4, 1.0, -6.0],
        1e-5
    ));
    // The ghost hangs from the recorded pelvis: the chest is 0.37 m above it at rest.
    let pelvis = picture.ghost[2].expect("shown");
    assert!(close(&pelvis.position, &[4.0, 1.0, -6.0], 1e-5));
    let chest = picture.ghost[0].expect("shown");
    assert!(
        close(&chest.position, &[4.0, 1.37, -6.0], 1e-5),
        "{chest:?}"
    );
}

// AC: MP-04.2
#[test]
fn without_gravity_one_metre_is_a_thousand_newtons_and_there_is_no_share() {
    let mut header = doll_header();
    header.physics.gravity = [0.0; 3];
    let mut step = rest_step(&header, 0);
    step.helper.force = [0.0, 1000.0, 0.0];
    let picture = paint(&header, &step);
    assert!(close(
        &picture.helper.expect("a force").vector,
        &[0.0, 1.0, 0.0],
        1e-5
    ));
    assert_eq!(picture.helper_share, None);
}

// AC: MP-04.2
#[test]
fn the_weight_uses_the_length_of_gravity_along_any_direction() {
    let mut header = doll_header();
    header.physics.gravity = [G, 0.0, 0.0];
    let mut step = rest_step(&header, 0);
    step.helper.force = [0.0, DOLL_MASS * G, 0.0];
    let picture = paint(&header, &step);
    assert!(close(
        &picture.helper.expect("a force").vector,
        &[0.0, 1.0, 0.0],
        1e-4
    ));
    assert!((picture.helper_share.expect("gravity") - 1.0).abs() < 1e-4);
}

// AC: MP-04.2
#[test]
fn no_force_and_no_contacts_show_no_arrows_and_a_share_of_zero() {
    let header = doll_header();
    let picture = paint(&header, &rest_step(&header, 0));
    assert_eq!((picture.helper, picture.contacts.len()), (None, 0));
    assert_eq!(picture.helper_share, Some(0.0));
    assert_eq!(picture.notes.len(), 0);
}

// AC: MP-04.2
#[test]
fn a_downward_force_gives_a_share_of_zero_and_still_an_arrow() {
    let header = doll_header();
    let mut step = rest_step(&header, 0);
    step.helper.force = [0.0, -200.0, 0.0];
    let picture = paint(&header, &step);
    assert_eq!(picture.helper_share, Some(0.0));
    assert!(picture.helper.expect("a force").vector[1] < 0.0);
}

// AC: MP-04.2
#[test]
fn a_step_that_does_not_fit_is_refused() {
    let header = doll_header();
    let mut painter = Painter::new(&header).expect("valid");
    let mut short_parts = rest_step(&header, 4);
    short_parts.parts.pop();
    let mut short_targets = rest_step(&header, 5);
    short_targets.targets.pop();
    let mut missing_part = rest_step(&header, 6);
    missing_part.contacts = vec![Contact {
        part: 5,
        other: ContactOther::Ground,
        point: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
        impulse: 1.0,
    }];
    let mut missing_other = rest_step(&header, 7);
    missing_other.contacts = vec![Contact {
        part: 0,
        other: ContactOther::Part(9),
        point: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
        impulse: 1.0,
    }];
    for step in [short_parts, short_targets, missing_part, missing_other] {
        let error = painter.step(&step).expect_err("does not fit");
        assert!(
            matches!(error, motion_viewer::error::ViewerError::StepDoesNotFit { step: n } if n == step.step),
            "{error:?}"
        );
    }
    assert!(painter.step(&rest_step(&header, 8)).is_ok());
}

// AC: MP-04.2
#[test]
fn a_header_that_breaks_a_rule_is_refused() {
    let mut header = doll_header();
    header.physics.steps_per_second = 0;
    assert!(matches!(
        Painter::new(&header),
        Err(motion_viewer::error::ViewerError::Format(_))
    ));
}
