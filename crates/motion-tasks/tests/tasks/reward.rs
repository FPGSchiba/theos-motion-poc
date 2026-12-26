//! The reward terms of the standing task on hand-built states (spec §5.5).

use motion_formats::episode::PartState;
use motion_tasks::standing::reward::{self, State, TERMS};
use motion_tasks::standing::settings::Weights;

const PELVIS: usize = 0;
const CHEST: usize = 1;
const REST_HEIGHT: f32 = 1.0;
const TOLERANCE: f64 = 1e-6;

fn upright_part(height: f32) -> PartState {
    PartState {
        position: [0.0, height, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        velocity: [0.0; 3],
        angular_velocity: [0.0; 3],
    }
}

/// A pelvis at rest height and an upright chest, nothing moving.
fn parts() -> Vec<PartState> {
    vec![upright_part(REST_HEIGHT), upright_part(REST_HEIGHT + 0.3)]
}

fn state<'a>(
    parts: &'a [PartState],
    angles: &'a [f32],
    action: &'a [f32],
    last_action: &'a [f32],
    terminated: bool,
) -> State<'a> {
    State {
        parts,
        pelvis: PELVIS,
        chest: CHEST,
        angles,
        action,
        last_action,
        terminated,
        rest_height: REST_HEIGHT,
    }
}

/// The value of the term called `name`.
fn value(name: &str, state: &State<'_>) -> f64 {
    let (_, term) = TERMS
        .iter()
        .find(|(term, _)| *term == name)
        .unwrap_or_else(|| panic!("no term `{name}`"));
    term(state)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < TOLERANCE, "{a} is not {b}");
}

fn standard_weights() -> Weights {
    Weights {
        alive: 1.0,
        upright: 2.0,
        height: 2.0,
        still: 0.1,
        pose: 0.05,
        action_rate: 0.01,
        fall: 50.0,
    }
}

// AC: MP-09.1
#[test]
fn the_terms_are_the_seven_of_the_spec_in_order() {
    let names: Vec<&str> = TERMS.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "alive",
            "upright",
            "height",
            "still",
            "pose",
            "action_rate",
            "fall"
        ]
    );
}

// AC: MP-09.1
#[test]
fn alive_is_one() {
    let parts = parts();
    near(value("alive", &state(&parts, &[], &[], &[], false)), 1.0);
    near(value("alive", &state(&parts, &[], &[], &[], true)), 1.0);
}

// AC: MP-09.1
#[test]
fn an_upright_chest_costs_nothing_and_a_tilt_of_60_degrees_costs_half() {
    let mut parts = parts();
    near(value("upright", &state(&parts, &[], &[], &[], false)), 0.0);
    let half = 30_f32.to_radians();
    parts[CHEST].rotation = [half.sin(), 0.0, 0.0, half.cos()];
    near(
        value("upright", &state(&parts, &[], &[], &[], false)),
        -(1.0 - 0.5),
    );
}

// AC: MP-09.1
#[test]
fn a_pelvis_below_its_rest_height_costs_the_distance() {
    let mut parts = parts();
    parts[PELVIS].position[1] = REST_HEIGHT - 0.1;
    near(value("height", &state(&parts, &[], &[], &[], false)), -0.1);
}

// AC: MP-09.1
#[test]
fn still_costs_the_square_of_the_horizontal_speed_only() {
    let mut parts = parts();
    parts[PELVIS].velocity = [3.0, 7.0, 4.0];
    near(value("still", &state(&parts, &[], &[], &[], false)), -25.0);
}

// AC: MP-09.1
#[test]
fn pose_costs_the_sum_of_the_squared_angles() {
    let parts = parts();
    near(
        value("pose", &state(&parts, &[0.1, -0.2], &[], &[], false)),
        -0.05,
    );
}

// AC: MP-09.1
#[test]
fn action_rate_costs_the_squared_change_of_the_targets() {
    let parts = parts();
    let s = state(&parts, &[], &[0.3, -0.1], &[0.2, -0.2], false);
    near(value("action_rate", &s), -0.02);
}

// AC: MP-09.1
#[test]
fn fall_is_minus_one_only_when_terminated() {
    let parts = parts();
    near(value("fall", &state(&parts, &[], &[], &[], false)), 0.0);
    near(value("fall", &state(&parts, &[], &[], &[], true)), -1.0);
}

// AC: MP-09.1
#[test]
fn the_weights_follow_the_terms() {
    assert_eq!(
        reward::weights(&standard_weights()),
        [1.0, 2.0, 2.0, 0.1, 0.05, 0.01, 50.0]
    );
}

// AC: MP-09.1
#[test]
fn every_reward_is_its_weight_times_its_value() {
    let mut parts = parts();
    parts[PELVIS].position[1] = REST_HEIGHT - 0.1;
    parts[PELVIS].velocity = [3.0, 0.0, 4.0];
    let s = state(&parts, &[0.1, -0.2], &[0.3, -0.1], &[0.2, -0.2], true);
    let weights = reward::weights(&standard_weights());
    let mut rewards = [f32::NAN; 7];
    reward::write(&s, &weights, &mut rewards);
    let expected = [1.0, 0.0, -0.2, -2.5, -0.0025, -0.0002, -50.0];
    for (got, want) in rewards.iter().zip(expected) {
        near(f64::from(*got), want);
    }
}
