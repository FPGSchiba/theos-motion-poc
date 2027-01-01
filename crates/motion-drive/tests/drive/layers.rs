//! A later clip over the walk: which joints it moves, how the chest is aimed and how it blends.
//! Every clip and body variant is synthetic.

use motion_clips::rotation::{about_y, angle, array, exp, log, quat, vec3};
use motion_clips::{Pose, part_states};
use motion_drive::Track;
use motion_formats::body::Body;
use motion_formats::clip::Clip;

use glam::{DQuat, DVec3};

use crate::stages::{
    PUNCH_AT, joint, played, punch_over_walk, rotated, sampler, stage_of, time, track_of,
};
use crate::synthetic::{human, punch, walk};

/// The joints of a leg, by their child part.
const LEGS: [&str; 6] = [
    "left_thigh",
    "left_shin",
    "left_foot",
    "right_thigh",
    "right_shin",
    "right_foot",
];

/// The rotation of the joint above `part`.
pub fn turn_of(body: &Body, pose: &Pose, part: &str) -> DQuat {
    quat(pose.joints[joint(body, part)].rotation)
}

/// The world rotation of `part`.
pub fn world_of(body: &Body, pose: &Pose, part: &str) -> DQuat {
    let states = part_states(body, pose).expect("part states");
    quat(states[body.part_index(part).expect("a part")].rotation)
}

/// The angle between two rotations, in rad.
pub fn apart(a: DQuat, b: DQuat) -> f64 {
    angle(a.inverse() * b)
}

/// The pose of `track` at the end of step `step`.
fn at(track: &Track, step: u32) -> Pose {
    track.pose(time(step)).expect("a pose")
}

// AC: MP-08.5
#[test]
fn legs_and_root_are_those_of_the_walk_at_every_step() {
    let body = human();
    let alone = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    let track = punch_over_walk(&body, 0.0);
    for step in 0..270 {
        let (pose, walk) = (at(&track, step), at(&alone, step));
        assert_eq!(pose.root, walk.root, "step {step}");
        for part in LEGS {
            let index = joint(&body, part);
            assert_eq!(pose.joints[index], walk.joints[index], "{part}, {step}");
        }
    }
}

// AC: MP-08.5
#[test]
fn the_chest_stands_as_in_the_punch_clip() {
    let body = human();
    let clip = punch(&body);
    let own = sampler(&body, &clip);
    // A base whose pelvis leans and is turned shows that the base's own rotation is taken out.
    let leaning = rotated(&walk(&body), exp(DVec3::new(0.1, 0.15, 0.0)));
    for base in [walk(&body), leaning] {
        for yaw in [0.0_f32, 0.8] {
            let stage = stage_of(&body, yaw, &[played(&base, 0), played(&clip, PUNCH_AT)]);
            let track = track_of(&stage);
            for k in 0..=14 {
                let into = 0.25 + 0.05 * f64::from(k);
                let pose = track.pose(2.0 + into).expect("a pose");
                let alone = own.sample(into).expect("a pose of the punch");
                let want = about_y(f64::from(yaw)) * world_of(&body, &alone, "chest");
                let error = apart(world_of(&body, &pose, "chest"), want);
                assert!(error < 1e-5, "yaw {yaw}, {into} s: {error} rad off");
            }
        }
    }
}

// AC: MP-08.5
#[test]
fn the_chest_of_a_leaning_punch_is_turned_about_the_vertical_of_the_world() {
    let body = human();
    // Turns about Y alone commute; a pelvis that leans shows that the scene's yaw comes last.
    let clip = rotated(&punch(&body), exp(DVec3::new(0.2, 0.0, 0.1)));
    let own = sampler(&body, &clip);
    let yaw = 0.8_f32;
    let stage = stage_of(
        &body,
        yaw,
        &[played(&walk(&body), 0), played(&clip, PUNCH_AT)],
    );
    let track = track_of(&stage);
    for k in 0..=14 {
        let into = 0.25 + 0.05 * f64::from(k);
        let pose = track.pose(2.0 + into).expect("a pose");
        let alone = own.sample(into).expect("a pose of the punch");
        let want = about_y(f64::from(yaw)) * world_of(&body, &alone, "chest");
        let error = apart(world_of(&body, &pose, "chest"), want);
        assert!(error < 1e-5, "{into} s: {error} rad off");
    }
}

// AC: MP-08.5
#[test]
fn a_chest_the_spine_cannot_reach_stops_at_the_limit() {
    const LIMIT: f32 = 0.872_664_6;
    let body = human();
    let walking = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    for further in [1.2, -1.2] {
        let turned = rotated(&punch(&body), about_y(further));
        let track = track_of(&stage_of(
            &body,
            0.0,
            &[played(&walk(&body), 0), played(&turned, PUNCH_AT)],
        ));
        // The first joint is the spine, and its second axis is Y.
        let angles: Vec<f32> = (110..200)
            .map(|step| at(&track, step).targets(&body)[1].angle.abs())
            .collect();
        assert!(angles.iter().all(|a| *a <= LIMIT + 1e-5), "{angles:?}");
        let most = angles.iter().copied().fold(0.0, f32::max);
        assert!((most - LIMIT).abs() < 1e-5, "{most}");
        // Half-way into the blend the clip asks for the whole turn, and the clamp comes first: the
        // spine is half-way between the walk and the limit, not at half of the turn or the limit.
        let [got, under] = [&track, &walking].map(|t| t.pose(2.125).expect("a pose"));
        let [got, under] = [&got, &under].map(|p| turn_of(&body, p, "chest"));
        let limit = about_y(f64::from(LIMIT).copysign(further));
        let error = apart(got, under.slerp(limit, 0.5));
        assert!(error < 1e-6, "{further}: {error} rad off");
    }
}

/// Compares every velocity of `track` with the difference of the angles over 2 ms.
fn assert_velocities(body: &Body, track: &Track) {
    const H: f64 = 1e-3;
    for step in 110..=200 {
        let t = time(step);
        let [before, now, after] = [t - H, t, t + H].map(|t| track.pose(t).expect("a pose"));
        let [low, targets, high] = [&before, &now, &after].map(|pose| pose.targets(body));
        let mut axis = 0;
        for (index, joint) in body.joints.iter().enumerate() {
            let error = if joint.axes.len() == 1 {
                let slope = f64::from(high[axis].angle - low[axis].angle) / (2.0 * H);
                (slope - f64::from(targets[axis].velocity)).abs()
            } else {
                let [r0, r1] = [&before, &after].map(|p| quat(p.joints[index].rotation));
                let frame = joint.frame.map_or(DQuat::IDENTITY, quat);
                let turned = log(r1 * r0.inverse()) / (2.0 * H);
                (turned - frame * vec3(now.joints[index].angular_velocity)).length()
            };
            assert!(error < 5e-3, "{}, step {step}: {error} rad/s", joint.name);
            axis += joint.axes.len();
        }
    }
}

// AC: MP-08.1
#[test]
fn the_velocity_is_the_derivative_of_the_angle_during_a_blend_and_after_it() {
    let body = human();
    assert_velocities(&body, &punch_over_walk(&body, 0.0));
}

#[test]
fn the_velocity_is_given_in_the_frame_of_the_joint() {
    let mut body = human();
    let shoulder = joint(&body, "right_upper_arm");
    body.joints[shoulder].frame = Some(array(exp(DVec3::new(0.4, 0.3, 0.0))));
    assert_velocities(&body, &punch_over_walk(&body, 0.0));
}

#[test]
fn the_blend_is_smooth() {
    let body = human();
    let alone = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    let track = punch_over_walk(&body, 0.0);
    let targets: Vec<_> = (110..200)
        .map(|step| at(&track, step).targets(&body))
        .collect();
    for (step, pair) in targets.windows(2).enumerate() {
        for (axis, (a, b)) in pair[0].iter().zip(&pair[1]).enumerate() {
            let change = (b.angle - a.angle).abs();
            assert!(change <= 0.25, "axis {axis}, step {step}: {change} rad");
        }
    }
    // The punch plays from 2.0 s to 3.2 s.
    for t in [0.0, 1.0, 1.99, 1.9995, 3.2005, 3.21, 4.0, 29.9] {
        assert_eq!(track.pose(t), alone.pose(t), "{t} s");
        assert_eq!(track.pose_held(t), alone.pose_held(t), "{t} s");
    }
}

#[test]
fn quaternions_of_opposite_sign_blend_the_short_way() {
    let body = human();
    let mut negated = punch(&body);
    let tracks = negated.joints.iter_mut().map(|track| &mut track.rotations);
    for rotations in tracks.chain([&mut negated.root.rotations]) {
        for q in rotations {
            *q = q.map(|x| -x);
        }
    }
    let track = punch_over_walk(&body, 0.0);
    let other = track_of(&stage_of(
        &body,
        0.0,
        &[played(&walk(&body), 0), played(&negated, PUNCH_AT)],
    ));
    for step in 110..200 {
        let (a, b) = (at(&track, step), at(&other, step));
        for (a, b) in a.joints.iter().zip(&b.joints) {
            let near = a
                .rotation
                .iter()
                .zip(b.rotation)
                .all(|(x, y)| (x - y).abs() < 1e-6);
            assert!(near, "step {step}: {a:?} and {b:?}");
        }
    }
}

/// Whether both arms of `pose` are those of `clip` at `seconds`.
fn arms_are(body: &Body, pose: &Pose, clip: &Clip, seconds: f64) -> bool {
    let own = sampler(body, clip).sample(seconds).expect("a pose");
    ["left", "right"].iter().all(|side| {
        ["upper_arm", "forearm", "hand"].iter().all(|part| {
            let part = format!("{side}_{part}");
            apart(turn_of(body, pose, &part), turn_of(body, &own, &part)) < 1e-6
        })
    })
}

#[test]
fn a_punch_at_step_0() {
    let body = human();
    let clip = punch(&body);
    let track = track_of(&stage_of(
        &body,
        0.0,
        &[played(&walk(&body), 0), played(&clip, 0)],
    ));
    for t in std::iter::once(0.0).chain((0..120).map(time)) {
        let pose = track.pose(t).expect("a pose");
        assert!(
            pose.joints
                .iter()
                .all(|j| j.angular_velocity.iter().all(|v| v.is_finite()))
        );
    }
    let pose = track.pose(0.6).expect("a pose");
    assert!(arms_are(&body, &pose, &clip, 0.6));
}

#[test]
fn the_velocity_of_a_punch_at_step_0_starts_as_that_of_the_walk() {
    // At 0 s the walk has no pose before it, so the difference is taken over the 1 ms after it.
    const H: f64 = 1e-3;
    // The error of that difference has three parts:
    // - the walk's own curvature, H/2 times its acceleration, at most 0.3 (2π)² rad/s² in the arms;
    // - the blend, whose weight 3 (H / 0.25 s)² after H moves a joint by that share of the angle
    //   between the two clips;
    // - the narrowing to `f32`, far below 1e-4 rad/s.
    let curvature = 0.5 * H * 0.3 * std::f64::consts::TAU.powi(2);
    let blend_per_rad = 3.0 * (H / 0.25).powi(2) / H;
    let body = human();
    let clip = punch(&body);
    let alone = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    let track = track_of(&stage_of(
        &body,
        0.0,
        &[played(&walk(&body), 0), played(&clip, 0)],
    ));
    let own = sampler(&body, &clip).sample(0.0).expect("a pose");
    let [got, want] = [&track, &alone].map(|t| t.pose(0.0).expect("a pose"));
    for (index, joint) in body.joints.iter().enumerate() {
        let part = &joint.child;
        let between = apart(turn_of(&body, &want, part), turn_of(&body, &own, part));
        let tolerance = curvature + blend_per_rad * between + 1e-4;
        let [got, want] = [&got, &want].map(|p| vec3(p.joints[index].angular_velocity));
        let error = (got - want).length();
        assert!(error < tolerance, "{part}: {error} of {tolerance} rad/s");
    }
    let shoulder = joint(&body, "right_upper_arm");
    let speed = vec3(want.joints[shoulder].angular_velocity).length();
    assert!(speed > 1.5, "the arm of the walk swings: {speed} rad/s");
}

#[test]
fn a_partial_weight_is_a_slerp_between_the_walk_and_the_punch() {
    let body = human();
    let alone = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    let track = punch_over_walk(&body, 0.0);
    let own = sampler(&body, &punch(&body));
    // Half and a quarter of the blend, where 3w² - 2w³ is 0.5 and 0.15625.
    for (into, weight) in [(0.125, 0.5), (0.0625, 0.156_25)] {
        let [got, under] = [&track, &alone].map(|t| t.pose(2.0 + into).expect("a pose"));
        let over = own.sample(into).expect("a pose of the punch");
        for part in ["left_upper_arm", "right_upper_arm", "right_forearm"] {
            let [got, under, over] = [&got, &under, &over].map(|p| turn_of(&body, p, part));
            assert!(apart(under, over) > 0.1, "{part}: the clips differ");
            let error = apart(got, under.slerp(over, weight));
            assert!(error < 1e-6, "{part}, {into} s: {error} rad off");
        }
    }
}

#[test]
fn a_punch_with_from() {
    let body = human();
    let clip = punch(&body);
    let mut late = played(&clip, PUNCH_AT);
    late.from = Some(0.4);
    let track = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0), late]));
    for step in 0..270 {
        at(&track, step);
    }
    let times = track.layer_times();
    assert!((times[0].end - 2.8).abs() < 1e-6, "{times:?}");
    let pose = track.pose(2.4).expect("a pose");
    assert!(arms_are(&body, &pose, &clip, f64::from(0.4_f32) + 0.4));
}

#[test]
fn a_punch_longer_than_the_scene() {
    let body = human();
    let mut stage = stage_of(
        &body,
        0.0,
        &[played(&walk(&body), 0), played(&punch(&body), PUNCH_AT)],
    );
    stage.scene.steps = 150;
    let track = track_of(&stage);
    for step in 0..150 {
        at(&track, step);
    }
    assert!(track.layer_times()[0].end > time(149));
}

#[test]
fn two_punches_that_overlap() {
    let body = human();
    let clip = punch(&body);
    let track = track_of(&stage_of(
        &body,
        0.0,
        &[
            played(&walk(&body), 0),
            played(&clip, 120),
            played(&clip, 138),
        ],
    ));
    let times = track.layer_times();
    assert_eq!(times.len(), 2);
    // The second has its full weight from 2.55 s, while the first plays until 3.2 s.
    for t in [2.56, 2.8, 3.0, 3.19] {
        assert!(times[1].full_from < t && t < times[0].end);
        let pose = track.pose(t).expect("a pose");
        assert!(arms_are(&body, &pose, &clip, t - 2.3), "{t} s");
    }
    let early = track.pose(2.56).expect("a pose");
    assert!(!arms_are(&body, &early, &clip, 0.56), "the first is over");
}
