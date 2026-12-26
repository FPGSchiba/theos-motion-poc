//! Tests of the joint position error and the pelvis drift (task 4). Everything is synthetic: the
//! reference is the walker's own start pose, moved or turned by hand, so every answer is known.

use std::f32::consts::{FRAC_PI_2, PI};

use motion_formats::conditions::Conditions;
use motion_formats::episode::EndReason;
use motion_metrics::{Episode, Input, JointPlaces, MetricsError, PartPose, Reference, Totals};

use crate::support::{episode, episode_with, fall_in_step, header, index, input, measures, value};

/// The pose of every part of the walker at rest.
fn rest() -> Vec<PartPose> {
    header()
        .start
        .iter()
        .map(|state| PartPose {
            position: state.position,
            rotation: state.rotation,
        })
        .collect()
}

/// `count` steps that all have the pose `pose`.
fn constant(count: usize, pose: &[PartPose]) -> Reference {
    Reference::new(vec![Some(pose.to_vec()); count])
}

/// The pose with every part moved by `by`.
fn moved(pose: &[PartPose], by: [f32; 3]) -> Vec<PartPose> {
    pose.iter()
        .map(|part| PartPose {
            position: [
                part.position[0] + by[0],
                part.position[1] + by[1],
                part.position[2] + by[2],
            ],
            rotation: part.rotation,
        })
        .collect()
}

/// The totals of `episode` against `reference`, as measures.
fn compared(episode: &Episode, reference: &Reference) -> Vec<motion_formats::results::Measure> {
    let input = Input {
        reference: Some(reference),
        ..input(episode)
    };
    Totals::of(&input)
        .expect("measured")
        .measures(&Conditions::default())
        .expect("no condition is reserved")
}

fn close(measure: Option<f64>, expected: f64) {
    let measure = measure.expect("written");
    assert!((measure - expected).abs() < 1e-4, "{measure} vs {expected}");
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_same_pose_has_no_error_and_no_drift() {
    let measures = compared(&episode(10, |_, _| {}), &constant(10, &rest()));
    close(value(&measures, "joint_error"), 0.0);
    close(value(&measures, "pelvis_drift"), 0.0);
    close(value(&measures, "compared_time"), 10.0 / 60.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_compared_time_follows_a_step_rate_other_than_60() {
    let mut header = header();
    header.physics.steps_per_second = 120;
    let episode = episode_with(header, 120, EndReason::Finished, |_, _| {});
    let measures = compared(&episode, &constant(120, &rest()));
    close(value(&measures, "compared_time"), 1.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn units_of_the_comparison() {
    let measures = compared(&episode(10, |_, _| {}), &constant(10, &rest()));
    let unit = |name: &str| {
        measures
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.unit.as_str())
    };
    assert_eq!(unit("compared_time"), Some("s"));
    assert_eq!(unit("joint_error"), Some("cm"));
    assert_eq!(unit("pelvis_drift"), Some("cm"));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_moved_clip_drifts_horizontally_but_has_no_error() {
    // 0.3 and 0.4 in the plane, 0.5 up: only the plane counts, sqrt(0.09 + 0.16) = 0.5 m.
    let reference = constant(10, &moved(&rest(), [0.3, 0.5, 0.4]));
    let measures = compared(&episode(10, |_, _| {}), &reference);
    close(value(&measures, "joint_error"), 0.0);
    close(value(&measures, "pelvis_drift"), 50.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn one_hand_moved_is_a_share_of_the_joints() {
    // Only the wrist is carried by the hand: 0.06 m over the walker's 6 joints is 1 cm.
    let mut pose = rest();
    pose[index("hand")].position[0] += 0.06;
    let measures = compared(&episode(10, |_, _| {}), &constant(10, &pose));
    close(value(&measures, "joint_error"), 1.0);
    close(value(&measures, "pelvis_drift"), 0.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn an_arm_turned_in_place_moves_only_the_anchor_it_carries() {
    // The arm is at (0.5, 1.5, 0) and carries the shoulder at (0.25, 1.5, 0), so 0.25 m to its
    // left. A quarter turn about Z puts the anchor 0.25 m below the arm instead: it moved by
    // 0.25 * sqrt(2) m. The wrist hangs on the hand, which did not turn.
    let mut pose = rest();
    let (sin, cos) = (FRAC_PI_2 / 2.0).sin_cos();
    pose[index("arm")].rotation = [0.0, 0.0, sin, cos];
    let measures = compared(&episode(10, |_, _| {}), &constant(10, &pose));
    let expected = 0.25 * 2.0_f64.sqrt() / 6.0 * 100.0;
    close(value(&measures, "joint_error"), expected);
}

// AC: MP-07.1, MP-07.3
#[test]
fn rotations_that_are_not_exactly_unit_are_normalised() {
    // The records hold rotations that are only about 1 long: 1.005 about nothing is still no turn.
    let episode = episode(10, |_, step| {
        for part in &mut step.parts {
            part.rotation = [0.0, 0.0, 0.0, 1.005];
        }
    });
    let measures = compared(&episode, &constant(10, &rest()));
    close(value(&measures, "joint_error"), 0.0);
}

/// The pose turned by `yaw` about the vertical through the pelvis.
fn turned(pose: &[PartPose], yaw: f32) -> Vec<PartPose> {
    let pelvis = pose[index("pelvis")].position;
    let (sin, cos) = yaw.sin_cos();
    let (half_sin, half_cos) = (yaw / 2.0).sin_cos();
    pose.iter()
        .map(|part| {
            let (x, z) = (part.position[0] - pelvis[0], part.position[2] - pelvis[2]);
            let r = part.rotation;
            // The turn (0, hs, 0, hc) times the rotation of the part.
            let rotation = [
                half_cos * r[0] + half_sin * r[2],
                half_cos * r[1] + half_sin * r[3],
                half_cos * r[2] - half_sin * r[0],
                half_cos * r[3] - half_sin * r[1],
            ];
            PartPose {
                position: [
                    pelvis[0] + cos * x + sin * z,
                    part.position[1],
                    pelvis[2] - sin * x + cos * z,
                ],
                rotation,
            }
        })
        .collect()
}

// AC: MP-07.1, MP-07.3
#[test]
fn body_and_clip_turned_alike_have_no_error() {
    let yaw = 0.7;
    let both = episode_with(header_turned(yaw), 10, EndReason::Finished, |_, _| {});
    let measures = compared(&both, &constant(10, &turned(&rest(), yaw)));
    close(value(&measures, "joint_error"), 0.0);
    close(value(&measures, "pelvis_drift"), 0.0);
}

/// The header whose start pose is the walker's turned by `yaw`; steps start from it.
fn header_turned(yaw: f32) -> motion_formats::episode::Header {
    let mut header = header();
    let pose = turned(&rest(), yaw);
    for (state, part) in header.start.iter_mut().zip(&pose) {
        state.position = part.position;
        state.rotation = part.rotation;
    }
    header
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_clip_turned_by_half_a_turn_is_wrong_by_twice_each_distance_from_the_pelvis() {
    // Horizontal distances of the joints from the pelvis: spine 0, neck 0, shoulder 0.25,
    // wrist 0.75, both hips 0.25. Twice their mean over 6 joints: 2 * 1.5 / 6 = 0.5 m.
    let reference = constant(10, &turned(&rest(), PI));
    let measures = compared(&episode(10, |_, _| {}), &reference);
    close(value(&measures, "joint_error"), 50.0);
    close(value(&measures, "pelvis_drift"), 0.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn steps_without_a_pose_are_not_compared() {
    let steps = vec![Some(rest()), None, Some(rest()), None, None];
    let measures = compared(&episode(10, |_, _| {}), &Reference::new(steps));
    close(value(&measures, "compared_time"), 2.0 / 60.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_reference_with_gaps_compares_what_it_has() {
    let steps = vec![Some(rest()), None, None, Some(rest()), Some(rest())];
    let measures = compared(&episode(10, |_, _| {}), &Reference::new(steps));
    close(value(&measures, "compared_time"), 3.0 / 60.0);
    close(value(&measures, "joint_error"), 0.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_longer_reference_is_allowed() {
    let measures = compared(&episode(10, |_, _| {}), &constant(50, &rest()));
    close(value(&measures, "compared_time"), 10.0 / 60.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn steps_after_the_fall_are_not_compared() {
    let episode = episode_with(header(), 10, EndReason::Fell, fall_in_step("pelvis", 4));
    // A pose that would be refused after the fall is not looked at.
    let mut steps = vec![Some(rest()); 10];
    steps[7] = Some(Vec::new());
    let measures = compared(&episode, &Reference::new(steps));
    close(value(&measures, "compared_time"), 4.0 / 60.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn episodes_weigh_by_their_compared_steps() {
    let pose = |drift: f32, hand: f32| {
        let mut pose = moved(&rest(), [0.0, 0.0, drift]);
        pose[index("hand")].position[0] += hand;
        pose
    };
    // Per step: errors 1 cm (hand 0.06 m) and 3 cm (0.18 m), drifts 0.2 m and 0.6 m.
    let short = compared_totals(10, &pose(0.2, 0.06));
    let long = compared_totals(30, &pose(0.6, 0.18));
    let measures = (short + long)
        .measures(&Conditions::default())
        .expect("no condition is reserved");
    close(
        value(&measures, "joint_error"),
        (10.0 * 1.0 + 30.0 * 3.0) / 40.0,
    );
    close(
        value(&measures, "pelvis_drift"),
        (10.0 * 20.0 + 30.0 * 60.0) / 40.0,
    );
    close(value(&measures, "compared_time"), 40.0 / 60.0);
}

fn compared_totals(steps: u32, pose: &[PartPose]) -> Totals {
    let episode = episode(steps, |_, _| {});
    let reference = constant(usize::try_from(steps).expect("small"), pose);
    Totals::of(&Input {
        reference: Some(&reference),
        ..input(&episode)
    })
    .expect("measured")
}

// AC: MP-07.1, MP-07.3
#[test]
fn without_a_reference_nothing_is_compared() {
    let measures = measures(&episode(10, |_, _| {}));
    assert_eq!(value(&measures, "compared_time"), Some(0.0));
    assert_eq!(value(&measures, "joint_error"), None);
    assert_eq!(value(&measures, "pelvis_drift"), None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_reference_with_no_pose_for_the_measured_steps_compares_nothing() {
    let measures = compared(&episode(10, |_, _| {}), &Reference::new(Vec::new()));
    assert_eq!(value(&measures, "compared_time"), Some(0.0));
    assert_eq!(value(&measures, "joint_error"), None);
    assert_eq!(value(&measures, "pelvis_drift"), None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_broken_episode_compares_nothing() {
    let broken = episode(10, |n, step| {
        if n == 5 {
            step.parts[0].position[0] = f32::NAN;
        }
    });
    let measures = compared(&broken, &constant(10, &rest()));
    assert_eq!(value(&measures, "compared_time"), Some(0.0));
    assert_eq!(value(&measures, "joint_error"), None);
    assert_eq!(value(&measures, "pelvis_drift"), None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_body_without_joints_has_a_drift_but_no_error() {
    let mut header = header();
    header.body.parts.truncate(1);
    header.body.joints.clear();
    header.start.truncate(1);
    let episode = episode_with(header, 10, EndReason::Finished, |_, _| {});
    let pose = moved(&rest()[..1], [0.0, 0.0, 0.2]);
    let measures = compared(&episode, &constant(10, &pose));
    assert_eq!(value(&measures, "joint_error"), None);
    close(value(&measures, "pelvis_drift"), 20.0);
    close(value(&measures, "compared_time"), 10.0 / 60.0);
}

/// The step that is named when the walker at rest is compared with a reference of `steps`; none
/// when the reference is accepted.
fn refused(steps: Vec<Option<Vec<PartPose>>>) -> Option<u32> {
    let episode = episode(10, |_, _| {});
    let reference = Reference::new(steps);
    let result = Totals::of(&Input {
        reference: Some(&reference),
        ..input(&episode)
    });
    match result {
        Err(MetricsError::Reference { step }) => Some(step),
        Ok(_) => None,
        Err(other) => panic!("another error: {other}"),
    }
}

/// Ten poses of which the one in step 3 is changed by `change`.
fn with_bad_step(change: impl Fn(&mut Vec<PartPose>)) -> Vec<Option<Vec<PartPose>>> {
    let mut bad = rest();
    change(&mut bad);
    (0..10)
        .map(|n| Some(if n == 3 { bad.clone() } else { rest() }))
        .collect()
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_pose_with_the_wrong_number_of_parts_is_refused() {
    assert_eq!(
        refused(with_bad_step(|pose| {
            pose.pop();
        })),
        Some(3)
    );
    assert_eq!(refused(with_bad_step(|pose| pose.push(pose[0]))), Some(3));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_number_that_is_not_finite_is_refused() {
    let nan = with_bad_step(|pose| pose[2].position[1] = f32::NAN);
    assert_eq!(refused(nan), Some(3));
    let inf = with_bad_step(|pose| pose[2].position[0] = f32::INFINITY);
    assert_eq!(refused(inf), Some(3));
    let rotation = with_bad_step(|pose| pose[2].rotation[3] = f32::NAN);
    assert_eq!(refused(rotation), Some(3));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_rotation_that_is_not_a_unit_is_refused() {
    let long = with_bad_step(|pose| pose[1].rotation = [0.0, 0.0, 0.0, 1.02]);
    assert_eq!(refused(long), Some(3));
    let zero = with_bad_step(|pose| pose[1].rotation = [0.0; 4]);
    assert_eq!(refused(zero), Some(3));
    let near = with_bad_step(|pose| pose[1].rotation = [0.0, 0.0, 0.0, 1.005]);
    assert_eq!(refused(near), None, "a length within 1e-2 of 1 is allowed");
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_refusal_names_the_first_bad_compared_step() {
    let mut steps = with_bad_step(|pose| pose[0].position[0] = f32::NAN);
    steps[5] = Some(Vec::new());
    assert_eq!(refused(steps), Some(3));
}

// AC: MP-10.1
#[test]
fn the_mean_of_the_joint_errors_is_the_metric() {
    let mut pose = rest();
    pose[index("hand")].position[0] += 0.06;
    pose[index("arm")].rotation = [0.0, 0.0, 0.3, 0.953_939_2];
    let measures = compared(&episode(10, |_, _| {}), &constant(10, &pose));
    let places = JointPlaces::of(&header().body).expect("a pelvis");
    let errors: Vec<f64> = places.errors(&rest(), &pose).collect();
    assert_eq!(errors.len(), 6);
    let mean = errors.iter().sum::<f64>() / 6.0;
    let metric = value(&measures, "joint_error").expect("written");
    assert!((100.0 * mean - metric).abs() < 1e-9, "{mean} vs {metric}");
}

// AC: MP-10.1
#[test]
fn a_body_without_a_pelvis_has_no_joint_places() {
    let mut body = header().body;
    for part in &mut body.parts {
        part.roles = None;
    }
    assert!(JointPlaces::of(&body).is_none());
}
