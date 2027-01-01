//! The two reward terms of the strike on hand-made states. The expected values are written out from the
//! formulas of the P12 spec, §5.5; no clip is read.

use motion_formats::episode::Step;
use motion_tasks::strike::reward::{StrikeReward, TERMS};
use motion_tasks::strike::schedule::Strike;
use motion_tasks::tracking::reward::TERMS as SHARED;

use motion_env::Environment;

use crate::imitation_observe::busy;
use crate::imitation_reward::step_of;
use crate::strike_episode::env;
use crate::strike_schedule::planned;
use crate::synthetic::human;

const DUE: u32 = 100;
const TARGET: [f32; 3] = [0.4, 1.3, 2.0];
/// The speed of the clip at its peak, in m/s.
const SPEED: f32 = 6.5;

/// The two terms at the end of `step`, with the weights and widths of the spec, for a fist `away` m from
/// the target that is `faster` than the clip, in m/s.
fn paid(strikes: &[Strike], step: u32, away: f32, faster: f32) -> [f32; 2] {
    let body = human();
    let hand = body.part_index("right_hand").expect("a hand");
    let pelvis = body.pelvis().expect("a pelvis");
    let mut parts = busy(&body);
    let [x, y, z] = TARGET;
    parts[hand].position = [x, y - away, z];
    // The pelvis moves too; only the speed relative to it counts.
    let [vx, vy, vz] = parts[pelvis].velocity;
    parts[hand].velocity = [vx, vy, vz + SPEED + faster];
    let now = Step {
        step,
        ..step_of(parts)
    };
    let mut out = [f32::NAN; 2];
    StrikeReward::new([(20.0, 0.2), (10.0, 1.5)], hand, pelvis).write(strikes, &now, &mut out);
    out
}

fn strikes() -> [Strike; 1] {
    [Strike {
        planned: planned(DUE, 7, [0.0; 3]),
        target: TARGET,
        speed: f64::from(SPEED),
    }]
}

fn near(found: [f32; 2], expected: [f64; 2]) {
    for (found, expected) in found.into_iter().zip(expected) {
        assert!(
            (f64::from(found) - expected).abs() < 1e-4,
            "{found} is not {expected}"
        );
    }
}

// AC: MP-12.1
#[test]
fn the_terms_of_the_strike_follow_the_fourteen_shared_ones() {
    let env = env(1, |_| ());
    let names: Vec<&str> = env.reward_terms().iter().map(String::as_str).collect();
    assert_eq!(names.len(), 16);
    assert!(names[..14].iter().eq(SHARED.iter().map(|term| &term.name)));
    assert_eq!(names[14..], ["strike_position", "strike_speed"]);
    assert_eq!(names[14..], TERMS);
}

// AC: MP-12.1
#[test]
fn both_terms_pay_in_the_due_step_and_the_ones_beside_it() {
    let e1 = (-1.0_f64).exp();
    for step in [DUE - 1, DUE, DUE + 1] {
        let paid = |away, faster| paid(&strikes(), step, away, faster);
        near(paid(0.0, 0.0), [20.0, 10.0]);
        near(paid(0.2, 0.0), [20.0 * e1, 10.0]);
        near(paid(0.0, 1.5), [20.0, 10.0 * e1]);
        near(paid(0.0, -1.5), [20.0, 10.0 * e1]);
        near(paid(0.4, 0.0), [20.0 * (-4.0_f64).exp(), 10.0]);
    }
}

// AC: MP-12.1
#[test]
fn outside_these_steps_and_without_a_strike_both_are_0() {
    let zero = |found: [f32; 2]| assert_eq!(found.map(f32::to_bits), [0; 2]);
    for away in [0.0, 0.2] {
        for step in [0, DUE - 7, DUE - 2, DUE + 2, DUE + 50] {
            zero(paid(&strikes(), step, away, 0.0));
        }
        for step in [0, DUE] {
            zero(paid(&[], step, away, 0.0));
        }
    }
}
