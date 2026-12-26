//! The charges of `imitation` (spec §5.5): the helper, sliding, scraping, action rate and falling,
//! on hand-made states. The fixtures are those of `imitation_reward`.

use motion_formats::body::Role;
use motion_formats::episode::{Contact, ContactOther, HelperWrench, PartState, Step};
use motion_metrics::{step_slide, weight_of};
use motion_sim::settings::standard;
use motion_sim::world::empty_step;
use motion_tasks::imitation::reward::{Fixed, TERMS};

use crate::imitation_reward::{Scene, helper, near, step_of};

fn with_force(s: &Scene, force: [f32; 3], torque: [f32; 3]) -> Step {
    Step {
        helper: HelperWrench { force, torque },
        ..step_of(s.doll.clone())
    }
}

// AC: MP-10.1
#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "forces in a step are f32; the weight is a few hundred N"
)]
fn helper_up_is_minus_the_upward_share_and_never_charges_a_push_down() {
    let s = Scene::new();
    let weight = weight_of(&s.body, standard().gravity);
    let half = with_force(&s, [0.0, (weight / 2.0) as f32, 0.0], [0.0; 3]);
    near(s.value_of("helper_up", &half), -0.5, "half the weight");
    let down = with_force(&s, [0.0, -100.0, 0.0], [0.0; 3]);
    near(s.value_of("helper_up", &down), 0.0, "down");
    near(s.value("helper_up"), 0.0, "no helper");
}

// AC: MP-10.1
#[test]
fn helper_side_is_minus_the_horizontal_force_over_the_weight() {
    let s = Scene::new();
    let weight = weight_of(&s.body, standard().gravity);
    let pull = with_force(&s, [3.0, 700.0, 4.0], [0.0; 3]);
    near(
        s.value_of("helper_side", &pull),
        -0.5 * 5.0 / weight,
        "(3, 4) N",
    );
    near(s.value("helper_side"), 0.0, "no helper");
}

// AC: MP-10.1
#[test]
fn helper_torque_is_minus_its_share_of_the_full_limit_and_0_when_the_limit_is_0() {
    let s = Scene::new();
    let full = with_force(&s, [0.0; 3], [6.0, 0.0, 8.0]);
    // |torque| = 10 = the full limit.
    near(s.value_of("helper_torque", &full), -0.25, "at the limit");
    near(s.value("helper_torque"), 0.0, "no helper");
    let mut zero = Scene::new();
    zero.fixed = Fixed::new(&zero.body, &helper(0.0), &standard()).expect("fixed");
    let torque = with_force(&zero, [0.0; 3], [6.0, 0.0, 8.0]);
    near(zero.value_of("helper_torque", &torque), 0.0, "limit 0");
}

/// A step in which every foot touches the ground at its own place.
fn standing_on(s: &Scene, parts: Vec<PartState>) -> Step {
    let contacts = s
        .part(Role::Foot)
        .into_iter()
        .map(|foot| Contact {
            part: u32::try_from(foot).expect("small"),
            other: ContactOther::Ground,
            point: parts[foot].position,
            normal: [0.0, 1.0, 0.0],
            impulse: 1.0,
        })
        .collect();
    Step {
        parts,
        contacts,
        ..empty_step()
    }
}

// AC: MP-10.1
#[test]
fn foot_slide_is_the_slide_over_dt_per_foot_at_most_2_and_0_without_a_step_before() {
    let s = Scene::new();
    let feet = s.part(Role::Foot);
    let before = standing_on(&s, s.doll.clone());
    let mut moved = s.doll.clone();
    moved[feet[0]].position[0] += 0.01; // 0.6 m/s
    moved[feet[1]].position[2] += 0.5; // far above the cap
    let now = standing_on(&s, moved);
    let slide = step_slide(&before, &now, feet[0]) * 60.0;
    assert!(
        (slide - 0.6).abs() < 1e-3,
        "the test foot slides 0.6 m/s: {slide}"
    );
    let zero = vec![0.0; s.body.axis_count()];
    let value = s.value_with("foot_slide", Some(&before), &now, &zero, &zero, false);
    near(value, -0.5 * (slide + 2.0), "slide");
    let none = s.value_with("foot_slide", None, &now, &zero, &zero, false);
    near(none, 0.0, "no step before");
}

// AC: MP-10.1
#[test]
fn foot_scrape_charges_a_touching_foot_whose_clip_foot_is_faster_than_1_m_s() {
    let mut s = Scene::new();
    let feet = s.part(Role::Foot);
    let now = standing_on(&s, s.doll.clone());
    let zero = vec![0.0; s.body.axis_count()];
    let scrape =
        |s: &Scene, now: &Step| s.value_with("foot_scrape", None, now, &zero, &zero, false);
    // Both clip feet at 1.5 m/s horizontally (0.9 and 1.2): both scrape, whatever the height.
    for &f in &feet {
        s.clip[f].velocity = [0.9, 7.0, 1.2];
    }
    near(scrape(&s, &now), -0.25 * 2.0, "both");
    // At exactly 1 m/s: nothing. (1, 0) is exact in f32; 0.6 and 0.8 are not, and would land a
    // hair above 1.
    s.clip[feet[0]].velocity = [1.0, 0.0, 0.0];
    s.clip[feet[1]].velocity = [0.0, 3.0, -1.0];
    near(scrape(&s, &now), 0.0, "exactly 1");
    // One foot fast, the other slow.
    s.clip[feet[0]].velocity = [2.0, 0.0, 0.0];
    near(scrape(&s, &now), -0.25, "one");
    // The fast clip foot, but the doll's foot is in the air.
    let air = step_of(s.doll.clone());
    near(scrape(&s, &air), 0.0, "in the air");
}

// AC: MP-10.1
#[test]
fn action_rate_and_fall_are_as_in_standing() {
    let s = Scene::new();
    let now = step_of(s.doll.clone());
    let rate = s.value_with(
        "action_rate",
        None,
        &now,
        &[1.0, 0.5, 0.0],
        &[0.0, 0.0, 0.0],
        false,
    );
    near(rate, -0.01 * 1.25, "action_rate");
    let fall = |terminated| s.value_with("fall", None, &now, &[0.0], &[0.0], terminated);
    near(fall(true), -50.0, "fell");
    near(fall(false), 0.0, "stands");
}

// AC: MP-10.1
#[test]
fn a_state_that_is_not_finite_does_not_panic() {
    let mut s = Scene::new();
    for part in &mut s.doll {
        part.position = [f32::NAN; 3];
        part.rotation = [f32::INFINITY; 4];
        part.velocity = [f32::NEG_INFINITY; 3];
    }
    let now = standing_on(&s, s.doll.clone());
    let out = s.rewards(Some(&now), &now, &[f32::NAN], &[0.0], true);
    assert_eq!(out.len(), TERMS.len());
}
