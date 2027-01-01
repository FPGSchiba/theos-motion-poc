//! What the policy is told of a strike: when, how long before, and where. The states and strikes are made
//! up in the test; no clip is read.

use glam::DVec3;
use motion_clips::rotation::{about_y, array, array3, vec3};
use motion_formats::episode::PartState;
use motion_tasks::strike::observe::write;
use motion_tasks::strike::schedule::Strike;

use crate::imitation_observe::{busy, moved, near, observed};
use crate::strike_schedule::planned;
use crate::synthetic::human;

const TARGET: [f32; 3] = [0.4, 1.3, 2.0];

fn strike(due: u32, notice: u32) -> Strike {
    Strike {
        planned: planned(due, notice, [0.0; 3]),
        target: TARGET,
        speed: 6.0,
    }
}

/// A pelvis at `position`, turned about the vertical axis by `yaw`.
fn pelvis(position: [f32; 3], yaw: f64) -> PartState {
    PartState {
        position,
        rotation: array(about_y(yaw)),
        velocity: [0.0; 3],
        angular_velocity: [0.0; 3],
    }
}

/// The five numbers before step `next`.
fn told(strikes: &[Strike], pelvis: &PartState, next: u32) -> [f32; 5] {
    let mut out = [f32::NAN; 5];
    write(strikes, pelvis, next, 1.0 / 60.0, &mut out);
    out
}

/// The five numbers of a strike that is due in `steps` steps, for a pelvis at the origin.
fn seen(steps: u16) -> [f32; 5] {
    let [x, y, z] = TARGET;
    [1.0, f32::from(steps) / 60.0, x, y, z]
}

// AC: MP-12.1
#[test]
fn a_strike_is_told_from_its_notice_to_the_step_after_the_due_one() {
    let pelvis = pelvis([0.0; 3], 0.0);
    let nothing = [0.0; 5];
    for (notice, first) in [(7, 94), (36, 65)] {
        let told = |next| told(&[strike(100, notice)], &pelvis, next);
        assert_eq!(told(0), nothing);
        assert_eq!(told(first - 1), nothing, "notice {notice}");
        for next in first..=101 {
            let steps = u16::try_from(101 - next).expect("a few steps");
            near(&told(next), &seen(steps));
        }
        near(
            &told(first),
            &seen(u16::try_from(notice).expect("a few steps")),
        );
        near(&told(101), &seen(0));
        assert_eq!(told(102), nothing, "notice {notice}");
    }
}

// AC: MP-12.1
#[test]
fn of_several_strikes_the_one_that_is_told_is_seen() {
    let pelvis = pelvis([0.0; 3], 0.0);
    let mut second = strike(250, 20);
    second.target = [0.0, 1.0, 5.0];
    let strikes = [strike(100, 7), second];
    near(&told(&strikes, &pelvis, 101), &seen(0));
    assert_eq!(told(&strikes, &pelvis, 200), [0.0; 5]);
    near(
        &told(&strikes, &pelvis, 231),
        &[1.0, 20.0 / 60.0, 0.0, 1.0, 5.0],
    );
    assert_eq!(told(&[], &pelvis, 231), [0.0; 5]);
}

// AC: MP-12.1
#[test]
fn a_turned_pelvis_sees_the_target_in_its_own_frame() {
    let own = DVec3::new(0.2, 0.3, 0.7);
    let place = DVec3::new(-1.0, 0.9, 4.0);
    let pelvis = pelvis(array3(place), 1.1);
    let mut strike = strike(100, 7);
    strike.target = array3(place + about_y(1.1) * own);
    near(&told(&[strike], &pelvis, 101)[2..], &array3(own));
}

// AC: MP-12.1
#[test]
fn turning_and_moving_doll_clip_and_target_together_changes_nothing() {
    let body = human();
    let place = body.pelvis().expect("a pelvis");
    let doll = busy(&body);
    let mut clip = busy(&body);
    clip[place].position = [0.3, 1.1, -0.2];
    let all = |doll: &[PartState], clip: &[PartState], strike: Strike| {
        let mut out = observed(&body, doll, clip);
        out.extend(told(&[strike], &doll[place], 97));
        out
    };
    let plain = all(&doll, &clip, strike(100, 7));
    assert_eq!(plain.len(), 188);
    let shift = DVec3::new(12.0, 0.0, -7.5);
    let mut other = strike(100, 7);
    other.target = array3(about_y(1.1) * vec3(TARGET) + shift);
    let doll_too = moved(&doll, 1.1, shift);
    near(&all(&doll_too, &moved(&clip, 1.1, shift), other), &plain);
    // The doll alone: the target stays where it is, so it is seen elsewhere.
    let alone = all(&doll_too, &clip, strike(100, 7));
    assert!((alone[187] - plain[187]).abs() > 0.1);
}
