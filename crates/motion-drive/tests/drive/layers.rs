//! A later clip over the walk: which joints it moves, how the chest is aimed and how it blends.
//! Every clip and body variant is synthetic.

use motion_clips::rotation::{about_y, angle, array, exp, log, quat, vec3};
use motion_clips::{Pose, part_states};
use motion_drive::Track;
use motion_formats::body::Body;
use motion_formats::clip::Clip;

use glam::{DQuat, DVec3};

use crate::stages::{
    PUNCH_AT, STEP, cut, joint, played, punch_over_walk, rotated, sampler, stage_of, time, track_of,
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
fn turn_of(body: &Body, pose: &Pose, part: &str) -> DQuat {
    quat(pose.joints[joint(body, part)].rotation)
}

/// The world rotation of `part`.
fn world_of(body: &Body, pose: &Pose, part: &str) -> DQuat {
    let states = part_states(body, pose).expect("part states");
    quat(states[body.part_index(part).expect("a part")].rotation)
}

/// The angle between two rotations, in rad.
fn apart(a: DQuat, b: DQuat) -> f64 {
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
fn a_chest_the_spine_cannot_reach_stops_at_the_limit() {
    const LIMIT: f32 = 0.872_664_6;
    let body = human();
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
    // At 0 s the walk has no pose before it, so the difference is taken on the other side.
    for t in std::iter::once(0.0).chain((0..120).map(time)) {
        let pose = track.pose(t).expect("a pose");
        assert!(
            pose.joints
                .iter()
                .all(|j| j.angular_velocity.iter().all(|v| v.is_finite()))
        );
    }
    assert!(arms_are(
        &body,
        &track.pose(0.6).expect("a pose"),
        &clip,
        0.6
    ));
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

#[test]
fn the_times_of_a_layer_are_in_episode_time() {
    let body = human();
    let alone = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    assert_eq!(alone.layer_times(), Vec::new());
    let times = punch_over_walk(&body, 0.0).layer_times();
    assert_eq!(times.len(), 1);
    let got = [
        times[0].start,
        times[0].full_from,
        times[0].full_to,
        times[0].end,
    ];
    for (got, want) in got.iter().zip([2.0, 2.25, 2.95, 3.2]) {
        assert!((got - want).abs() < 1e-9, "{times:?}");
    }
}

#[test]
fn a_later_clip_that_is_cyclic_or_plays_for_less_than_half_a_second_is_refused() {
    let body = human();
    let base = walk(&body);
    let clip = punch(&body);
    // The message of the refusal, or `None` for a clip that is accepted.
    let refusal = |later: &Clip, from: Option<f32>| {
        let mut later = played(later, PUNCH_AT);
        later.file = "clips/later.clip.json".to_owned();
        later.from = from;
        let stage = stage_of(&body, 0.0, &[played(&base, 0), later]);
        Track::new(&stage, STEP).err().map(|e| e.to_string())
    };
    let cyclic = refusal(&base, None).expect("a cyclic clip is refused");
    assert!(cyclic.contains("clips/later.clip.json"), "{cyclic}");
    assert!(cyclic.contains("cyclic"), "{cyclic}");
    for (later, from) in [(cut(&clip, 30), None), (clip.clone(), Some(0.71))] {
        let short = refusal(&later, from).expect("a short clip is refused");
        assert!(short.contains("clips/later.clip.json"), "{short}");
        assert!(short.contains("0.5 s"), "{short}");
    }
    assert!(
        refusal(&clip, Some(5.0)).is_some(),
        "it starts past its end"
    );
    // Exactly 0.5 s, also where the `f32` of `from` is a little more than the number written.
    assert_eq!(refusal(&cut(&clip, 31), None), None);
    assert_eq!(refusal(&clip, Some(0.7)), None);
    assert_eq!(refusal(&cut(&clip, 67), Some(0.6)), None);
}
