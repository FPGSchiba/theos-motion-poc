//! The reward terms of `imitation` on hand-made states (spec §5.5). The expected values are written
//! out from the formulas of the spec; no clip is read. The body is the human body of the repository.

use std::collections::BTreeMap;

use glam::DVec3;
use motion_clips::rotation::{about_y, array, array3, exp, quat};
use motion_formats::body::{Body, Role};
use motion_formats::episode::{PartState, Step};
use motion_formats::scene::HelperSettings;
use motion_metrics::{JointPlaces, PartPose};
use motion_sim::settings::standard;
use motion_sim::world::empty_step;
use motion_tasks::TaskError;
use motion_tasks::imitation::reward::{Fixed, Kind, State, TERMS, Weighted};
use motion_tasks::imitation::settings::TermSettings;
use motion_tasks::parts::with_role;

use crate::synthetic::human;

const TOLERANCE: f64 = 1e-5;
const E1: f64 = -1.0;

/// Name, weight and sigma of every term as spec §5.5 starts them.
fn table() -> BTreeMap<String, TermSettings> {
    #[expect(
        clippy::approx_constant,
        reason = "the spec's sigma is 3.14 rad/s, not π"
    )]
    let terms: [(&str, f64, Option<f64>); 14] = [
        ("root_position", 0.5, Some(0.3)),
        ("root_rotation", 0.5, Some(0.4)),
        ("joint_position", 1.5, Some(0.15)),
        ("body_rotation", 1.0, Some(0.4)),
        ("body_velocity", 1.0, Some(1.0)),
        ("body_angular_velocity", 0.5, Some(3.14)),
        ("end_effectors", 0.5, Some(0.10)),
        ("helper_up", 1.0, None),
        ("helper_side", 0.5, None),
        ("helper_torque", 0.25, None),
        ("foot_slide", 0.5, None),
        ("foot_scrape", 0.25, None),
        ("action_rate", 0.01, None),
        ("fall", 50.0, None),
    ];
    terms
        .into_iter()
        .map(|(name, weight, sigma)| (name.to_owned(), TermSettings { weight, sigma }))
        .collect()
}

pub(crate) fn helper(max_upright_torque: f32) -> HelperSettings {
    HelperSettings {
        hip_height: 1.0,
        stiffness: 1000.0,
        damping: 100.0,
        side_stiffness: 500.0,
        side_damping: 50.0,
        upright_stiffness: 100.0,
        upright_damping: 10.0,
        max_up_force: 800.0,
        max_side_force: 200.0,
        max_upright_torque,
    }
}

/// A body whose every part has its own place, turn and speed, so no error can cancel by luck.
fn clip_parts(body: &Body) -> Vec<PartState> {
    (0..body.parts.len())
        .map(|i| {
            let k = f64::from(u16::try_from(i).expect("a small index"));
            PartState {
                position: array3(DVec3::new(0.1 * k, 1.0 + 0.02 * k, 0.3 - 0.05 * k)),
                rotation: array(exp(DVec3::new(0.1 * k, 0.05 * k - 0.3, 0.2 - 0.03 * k))),
                velocity: array3(DVec3::new(0.2 * k, -0.1, 0.4 - 0.1 * k)),
                angular_velocity: array3(DVec3::new(0.3, 0.1 * k, -0.2)),
            }
        })
        .collect()
}

pub(crate) fn step_of(parts: Vec<PartState>) -> Step {
    Step {
        parts,
        ..empty_step()
    }
}

pub(crate) struct Scene {
    pub(crate) body: Body,
    pub(crate) fixed: Fixed,
    weighted: Weighted,
    pub(crate) clip: Vec<PartState>,
    pub(crate) doll: Vec<PartState>,
}

impl Scene {
    /// A doll that is exactly the clip.
    pub(crate) fn new() -> Self {
        let body = human();
        let fixed = Fixed::new(&body, &helper(10.0), &standard()).expect("the human body");
        let clip = clip_parts(&body);
        Self {
            body,
            fixed,
            weighted: Weighted::of(&table()).expect("the table"),
            doll: clip.clone(),
            clip,
        }
    }

    /// The weighted rewards of `now`, with the step before and the actions given.
    pub(crate) fn rewards(
        &self,
        before: Option<&Step>,
        now: &Step,
        action: &[f32],
        last: &[f32],
        terminated: bool,
    ) -> Vec<f32> {
        let state = State {
            fixed: &self.fixed,
            before,
            now,
            clip: &self.clip,
            action,
            last_action: last,
            terminated,
        };
        let mut out = vec![0.0; TERMS.len()];
        self.weighted.write(&state, &mut out);
        out
    }

    /// The weighted value of one term for the doll in `self.doll`, no helper, no contacts.
    pub(crate) fn value(&self, name: &str) -> f64 {
        let now = step_of(self.doll.clone());
        self.value_of(name, &now)
    }

    pub(crate) fn value_of(&self, name: &str, now: &Step) -> f64 {
        let zero = vec![0.0; self.body.axis_count()];
        self.value_with(name, None, now, &zero, &zero, false)
    }

    pub(crate) fn value_with(
        &self,
        name: &str,
        before: Option<&Step>,
        now: &Step,
        action: &[f32],
        last: &[f32],
        terminated: bool,
    ) -> f64 {
        let at = TERMS.iter().position(|t| t.name == name).expect("a term");
        f64::from(self.rewards(before, now, action, last, terminated)[at])
    }

    pub(crate) fn part(&self, role: Role) -> Vec<usize> {
        with_role(&self.body, role)
    }
}

pub(crate) fn near(found: f64, expected: f64, what: &str) {
    assert!(
        (found - expected).abs() < TOLERANCE,
        "{what}: {found} is not {expected}"
    );
}

// AC: MP-10.1
#[test]
fn the_terms_are_the_fourteen_of_the_spec_tracking_first() {
    let names: Vec<&str> = TERMS.iter().map(|t| t.name).collect();
    assert_eq!(
        names,
        [
            "root_position",
            "root_rotation",
            "joint_position",
            "body_rotation",
            "body_velocity",
            "body_angular_velocity",
            "end_effectors",
            "helper_up",
            "helper_side",
            "helper_torque",
            "foot_slide",
            "foot_scrape",
            "action_rate",
            "fall",
        ]
    );
    let tracking = TERMS
        .iter()
        .take_while(|t| matches!(t.kind, Kind::Tracking(_)))
        .count();
    assert_eq!(tracking, 7, "the seven tracking terms come first");
}

// AC: MP-10.1
#[test]
fn at_the_clips_own_state_every_tracking_term_is_its_weight_and_the_costs_are_zero() {
    let s = Scene::new();
    let now = step_of(s.doll.clone());
    let out = s.rewards(None, &now, &[0.0], &[0.0], false);
    for (term, reward) in TERMS.iter().zip(out) {
        let want = if matches!(term.kind, Kind::Tracking(_)) {
            table()[term.name].weight
        } else {
            0.0
        };
        near(f64::from(reward), want, term.name);
    }
}

// AC: MP-10.1
#[test]
fn root_position_30_cm_away_is_the_weight_over_e() {
    let mut s = Scene::new();
    s.doll[0].position[0] += 0.3;
    near(s.value("root_position"), 0.5 * E1.exp(), "root_position");
    // The distance is in 3D: 0.3 m straight up is the same.
    let mut s = Scene::new();
    s.doll[0].position[1] += 0.3;
    near(s.value("root_position"), 0.5 * E1.exp(), "up");
}

// AC: MP-10.1
#[test]
fn root_rotation_04_rad_is_the_weight_over_e_for_either_sign_of_the_quaternion() {
    let mut s = Scene::new();
    let turned = quat(s.clip[0].rotation) * about_y(0.4);
    s.doll[0].rotation = array(turned);
    near(s.value("root_rotation"), 0.5 * E1.exp(), "root_rotation");
    s.doll[0].rotation = array(-turned);
    near(s.value("root_rotation"), 0.5 * E1.exp(), "-q");
}

// AC: MP-10.1
#[test]
fn joint_position_is_exp_of_the_mean_squared_joint_error_and_ignores_the_place_of_the_doll() {
    let mut s = Scene::new();
    for (i, part) in s.doll.iter_mut().enumerate() {
        let k = f32::from(u8::try_from(i).expect("small"));
        part.position[0] += 0.01 * k;
        part.position[2] -= 0.02 * (k % 3.0);
    }
    let poses = |parts: &[PartState]| -> Vec<PartPose> {
        parts
            .iter()
            .map(|p| PartPose {
                position: p.position,
                rotation: p.rotation,
            })
            .collect()
    };
    let places = JointPlaces::of(&s.body).expect("a pelvis");
    let errors: Vec<f64> = places.errors(&poses(&s.doll), &poses(&s.clip)).collect();
    let count = f64::from(u8::try_from(errors.len()).expect("few joints"));
    let mean = errors.iter().map(|e| e * e).sum::<f64>() / count;
    assert!(mean > 1e-6, "the test needs a real error, got {mean}");
    near(
        s.value("joint_position"),
        1.5 * (-mean / (0.15 * 0.15)).exp(),
        "joint_position",
    );
    // The whole doll moved: nothing changes.
    let mut s = Scene::new();
    for part in &mut s.doll {
        part.position[0] += 2.0;
        part.position[1] -= 0.4;
        part.position[2] += 5.0;
    }
    near(s.value("joint_position"), 1.5, "moved");
}

// AC: MP-10.1
#[test]
fn body_rotation_is_the_mean_over_all_parts() {
    let mut s = Scene::new();
    assert_eq!(s.doll.len(), 15, "the human body has 15 parts");
    s.doll[3].rotation = array(quat(s.clip[3].rotation) * about_y(0.4));
    // e² = 0.4² / 15, sigma 0.4: exp(-1/15).
    near(
        s.value("body_rotation"),
        (-1.0_f64 / 15.0).exp(),
        "body_rotation",
    );
}

// AC: MP-10.1
#[test]
fn body_velocity_one_part_1_m_s_off_is_the_mean_over_15_parts() {
    let mut s = Scene::new();
    s.doll[5].velocity[1] += 1.0;
    near(
        s.value("body_velocity"),
        (-1.0_f64 / 15.0).exp(),
        "body_velocity",
    );
}

// AC: MP-10.1
#[test]
#[expect(
    clippy::approx_constant,
    reason = "the spec's sigma is 3.14 rad/s, not π"
)]
fn body_angular_velocity_one_part_1_rad_s_off_is_the_mean_over_15_parts() {
    let mut s = Scene::new();
    s.doll[5].angular_velocity[2] -= 1.0;
    near(
        s.value("body_angular_velocity"),
        0.5 * (-(1.0_f64 / 15.0) / (3.14 * 3.14)).exp(),
        "body_angular_velocity",
    );
}

// AC: MP-10.1
#[test]
fn end_effectors_leave_out_the_height_of_the_feet_but_not_of_the_hands() {
    let probe = Scene::new();
    let (feet, hands) = (probe.part(Role::Foot), probe.part(Role::Striker));
    assert_eq!((feet.len(), hands.len()), (2, 2));
    // Both feet 5 cm higher: nothing.
    let mut s = Scene::new();
    for &f in &feet {
        s.doll[f].position[1] += 0.05;
    }
    near(s.value("end_effectors"), 0.5, "feet higher");
    // Both feet 5 cm sideways: e² = 2 * 0.05² / 4 parts.
    let mut s = Scene::new();
    for &f in &feet {
        s.doll[f].position[0] += 0.05;
    }
    near(
        s.value("end_effectors"),
        0.5 * (-(2.0_f64 * 0.05 * 0.05 / 4.0) / 0.01).exp(),
        "feet sideways",
    );
    // A hand 5 cm higher counts.
    let mut s = Scene::new();
    s.doll[hands[0]].position[1] += 0.05;
    near(
        s.value("end_effectors"),
        0.5 * (-(0.05_f64 * 0.05 / 4.0) / 0.01).exp(),
        "hand higher",
    );
}

// AC: MP-10.1
#[test]
fn a_body_without_a_hand_two_feet_or_weight_is_refused_with_a_typed_error() {
    let physics = standard();
    let refused = |body: &Body, word: &str| {
        let error = Fixed::new(body, &helper(10.0), &physics).expect_err("refused");
        assert!(matches!(error, TaskError::Observe { .. }), "{error}");
        assert!(error.to_string().contains(word), "{error}");
    };
    let mut body = human();
    for place in with_role(&body, Role::Striker) {
        body.parts[place].roles = None;
    }
    refused(&body, "hand");
    let mut body = human();
    let foot = with_role(&body, Role::Foot)[0];
    body.parts[foot].roles = None;
    refused(&body, "two feet");
    let mut body = human();
    for part in &mut body.parts {
        part.mass = 0.0;
    }
    refused(&body, "weight");
}

// AC: MP-10.1
#[test]
fn weights_refuse_a_missing_unknown_or_misplaced_term() {
    let mut missing = table();
    missing.remove("fall");
    assert!(Weighted::of(&missing).is_err());
    let mut extra = table();
    extra.insert(
        "bonus".to_owned(),
        TermSettings {
            weight: 1.0,
            sigma: None,
        },
    );
    assert!(Weighted::of(&extra).is_err());
    let mut no_sigma = table();
    no_sigma.get_mut("root_position").expect("term").sigma = None;
    assert!(Weighted::of(&no_sigma).is_err());
    let mut sigma = table();
    sigma.get_mut("fall").expect("term").sigma = Some(1.0);
    assert!(Weighted::of(&sigma).is_err());
}
