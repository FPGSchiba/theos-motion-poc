//! A later clip on other bodies than the human one, and over a base that ends.

use motion_clips::part_states;
use motion_clips::rotation::{about_y, angle, quat};
use motion_formats::body::{Body, Role};

use crate::stages::{
    PUNCH_AT, cut, joint, played, punch_over_walk, sampler, stage_of, time, track_of,
};
use crate::synthetic::{human, punch};

/// How far the world rotation of `part` is from that of the punch turned by `yaw`, 0.6 s into it.
fn off_the_punch(body: &Body, part: &str, yaw: f32) -> f64 {
    let index = body.part_index(part).expect("a part");
    let track = punch_over_walk(body, yaw);
    let pose = track.pose(2.6).expect("a pose");
    let own = sampler(body, &punch(body)).sample(0.6).expect("a pose");
    let [got, own] =
        [pose, own].map(|p| quat(part_states(body, &p).expect("part states")[index].rotation));
    angle(got.inverse() * about_y(f64::from(yaw)) * own)
}

#[test]
fn without_feet_every_joint_comes_from_the_punch() {
    let mut body = human();
    for part in &mut body.parts {
        if part.roles.as_ref().is_some_and(|r| r.contains(&Role::Foot)) {
            part.roles = None;
        }
    }
    for part in ["chest", "right_hand", "left_foot", "right_foot"] {
        let error = off_the_punch(&body, part, 0.8);
        assert!(error < 1e-5, "{part}: {error} rad off");
    }
}

#[test]
fn every_joint_from_the_pelvis_to_the_upper_body_is_aimed() {
    let mut body = human();
    for joint in &mut body.joints {
        if joint.child == "left_upper_arm" {
            joint.parent = "pelvis".to_owned();
        }
    }
    for part in ["chest", "left_upper_arm"] {
        let error = off_the_punch(&body, part, 0.8);
        assert!(error < 1e-5, "{part}: {error} rad off");
    }
}

#[test]
fn the_order_of_the_joints_does_not_matter() {
    let body = human();
    let mut reversed = body.clone();
    reversed.joints.reverse();
    let [track, other] = [&body, &reversed].map(|b| punch_over_walk(b, 0.8));
    for step in 110..200 {
        let a = part_states(&body, &track.pose(time(step)).expect("a pose")).expect("states");
        let b = part_states(&reversed, &other.pose(time(step)).expect("a pose")).expect("states");
        for (a, b) in a.iter().zip(&b) {
            let near = a
                .position
                .iter()
                .zip(b.position)
                .all(|(x, y)| (x - y).abs() < 1e-6);
            assert!(near, "step {step}: {a:?} and {b:?}");
        }
    }
}

#[test]
fn over_a_base_that_has_ended_the_arms_still_play() {
    let body = human();
    let clip = punch(&body);
    // The base ends at 1.2 s; the later clip plays from 2.0 s, and in the second case from 0.7 s.
    for (start_step, into) in [(PUNCH_AT, 0.6), (42, 0.6)] {
        let stage = stage_of(&body, 0.0, &[played(&clip, 0), played(&clip, start_step)]);
        let track = track_of(&stage);
        let t = f64::from(start_step) / 60.0 + into;
        assert!(t > 1.2 && track.pose(t).is_none());
        let held = track.pose_held(t);
        let own = sampler(&body, &clip).sample(into).expect("a pose");
        assert_eq!(held.root.velocity, [0.0; 3]);
        let elbow = joint(&body, "right_forearm");
        let [got, want] = [&held, &own].map(|p| quat(p.joints[elbow].rotation));
        assert!(angle(got.inverse() * want) < 1e-6);
        let [got, want] = [&held, &own].map(|p| p.joints[elbow].angular_velocity[1]);
        assert!(want.abs() > 5.0, "the elbow is opening: {want} rad/s");
        // The clip's acceleration jumps from frame to frame, which a difference over 2 ms sees.
        assert!((got - want).abs() < 0.1, "{got} and {want} rad/s");
    }
}

#[test]
fn a_velocity_at_the_very_end_of_the_base_is_that_of_the_side_it_has() {
    let body = human();
    let clip = punch(&body);
    // The base ends at 0.6 s with its pelvis turning. Both clips turn it alike, so the spine turns
    // as in the clip; with the held pelvis after the end it would seem to turn slower.
    let stage = stage_of(&body, 0.0, &[played(&cut(&clip, 37), 0), played(&clip, 0)]);
    let pose = track_of(&stage).pose(0.6).expect("the last pose");
    let own = sampler(&body, &clip).sample(0.6).expect("a pose");
    let [got, want] = [&pose, &own].map(|p| p.joints[joint(&body, "chest")].angular_velocity[1]);
    assert!(want > 1.5, "the chest is turning: {want} rad/s");
    assert!((got - want).abs() < 0.05, "{got} and {want} rad/s");
}

#[test]
fn a_base_that_plays_for_less_than_the_difference_gives_no_nan() {
    let body = human();
    let clip = punch(&body);
    let mut base = played(&clip, 0);
    // Half a millisecond before the end: neither side of 0 s has a pose.
    base.from = Some(1.1995);
    let track = track_of(&stage_of(&body, 0.0, &[base, played(&clip, 0)]));
    let pose = track.pose(0.0).expect("a pose");
    assert!(
        pose.joints
            .iter()
            .all(|j| j.angular_velocity.iter().all(|v| v.is_finite()))
    );
}
