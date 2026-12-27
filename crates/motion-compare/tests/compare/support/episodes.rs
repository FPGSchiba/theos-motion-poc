//! Synthetic recordings of the ten fixed scenes on both sides, and results files that agree with
//! them. Nothing was simulated: the example doll of the contracts gets two feet, and its parts are
//! moved by hand.
//!
//! The tests of `motion compare` include this file too, so it holds only what they also need.

use std::io::Cursor;

use motion_compare::recordings::{FIXED_SCENES, Side};
use motion_formats::body::{Body, Joint, Part, Role, Shape};
use motion_formats::episode::{
    Contact, ContactOther, EndReason, EpisodeReader, Header, HelperWrench, PartState, Step,
};
use motion_formats::ground::Ground;
use motion_formats::results::{Measure, Physics, Results};
use motion_metrics::{Episode, Input, StrikeMode, Totals};

use super::results::{CHECKPOINT, Files, Given, RUN, best_setting, conditions_of, text};

/// The scene in which no foot touches the ground, so it has no `foot_sliding`.
pub const WITHOUT_FOOTSTEP: &str = "walk-shoves-3";
/// The scene in which both dolls fall.
pub const WITH_FALL: &str = "walk-punch";

const STEPS: u32 = 30;
/// The step from which the pelvis of [`WITH_FALL`] lies on the ground.
const FALL: u32 = 20;
/// The height of the standing pelvis in m, far above every bump.
const STANDING: f32 = 0.9;

impl Files {
    /// As [`Files::valid`], but the values of the fixed scenes are those of [`episode`].
    pub fn of_episodes() -> Self {
        let mut files = Self::valid();
        for (place, scene) in FIXED_SCENES.into_iter().enumerate() {
            // The episodes have no clip to measure an error against, so each value is its own.
            let error = 1.0 + f64::from(u16::try_from(place).unwrap());
            let mut p08 = best_setting();
            p08.push(("scene", text(scene)));
            replace(&mut files.r1, &p08, &episode(scene, Side::P08), error);
            let p10 = [("controller", text("policy")), ("scenes", text(scene))];
            replace(&mut files.r3, &p10, &episode(scene, Side::P10), error + 0.5);
        }
        files
    }
}

/// Puts what `episode` measures in the place of the values at `point`.
fn replace(results: &mut Results, point: Given<'_>, episode: &Episode, joint_error: f64) {
    let conditions = conditions_of(point);
    results
        .values
        .retain(|value| value.conditions != conditions);
    let input = Input {
        episode,
        strikes: StrikeMode::Skip,
        reference: None,
    };
    let totals = Totals::of(&input).unwrap();
    let measured = totals.measures(conditions.as_ref().unwrap()).unwrap();
    results.values.extend(measured);
    results.values.push(Measure {
        name: "joint_error".to_owned(),
        value: joint_error,
        unit: "cm".to_owned(),
        conditions,
    });
}

/// The recording of `scene` on `side`. The learned doll gets less help and slides less.
pub fn episode(scene: &str, side: Side) -> Episode {
    let header = header(scene, side);
    let steps = (0..STEPS).map(|n| step(&header, side, n)).collect();
    Episode::new(header, steps, EndReason::Finished).unwrap()
}

fn header(scene: &str, side: Side) -> Header {
    let example = include_bytes!("../../../../../docs/contracts/examples/fall.episode.msgpack");
    let mut header = EpisodeReader::new(Cursor::new(example))
        .unwrap()
        .header()
        .clone();
    let place = FIXED_SCENES.iter().position(|name| *name == scene).unwrap();
    let seed = u64::try_from(place).unwrap();
    add_feet(&mut header.body);
    scene.clone_into(&mut header.scene.name);
    header.scene.seed = seed;
    header.scene.ground = if scene.starts_with("walk-bumps") {
        Ground::Bumpy {
            friction: 0.8,
            height: 0.05,
            cell: 0.25,
            size: 8.0,
            seed,
        }
    } else {
        Ground::Flat { friction: 0.8 }
    };
    header.start = states(&header.body, STANDING, 0.0);
    let Physics::Rapier(physics) = Files::valid().r1.physics else {
        panic!("the synthetic files have physics settings");
    };
    header.physics = physics;
    // Each side has its own helper, which a pair may differ in.
    let helper = header.scene.helper.as_mut().unwrap();
    helper.stiffness = match side {
        Side::P08 => 2000.0,
        Side::P10 => 500.0,
    };
    // Two runs, so two commits.
    (header.controller, header.conditions, header.commit) = match side {
        Side::P08 => (
            "synthetic motors and helper".to_owned(),
            conditions_of(&best_setting()),
            "8".repeat(40),
        ),
        Side::P10 => (
            format!("policy {RUN}/{CHECKPOINT}"),
            conditions_of(&[("level", text("synthetic"))]),
            "a".repeat(40),
        ),
    };
    header
}

fn add_feet(body: &mut Body) {
    for (name, x) in [("left_foot", 0.1), ("right_foot", -0.1)] {
        let mut axes = body.joints[0].axes.clone();
        axes.truncate(1);
        body.joints.push(Joint {
            name: format!("{name}_joint"),
            parent: "pelvis".to_owned(),
            child: name.to_owned(),
            anchor: [x, 0.05, 0.0],
            frame: None,
            axes,
        });
        body.parts.push(Part {
            name: name.to_owned(),
            shape: Shape::Ball { radius: 0.05 },
            mass: 1.0,
            position: [x, 0.05, 0.0],
            friction: 0.8,
            roles: Some(vec![Role::Foot]),
        });
    }
}

fn step(header: &Header, side: Side, n: u32) -> Step {
    let scene = &header.scene;
    let (force, per_step) = match side {
        Side::P08 => (311.0, 0.013),
        Side::P10 => (17.0, 0.0011),
    };
    let time = f32::from(u16::try_from(n).unwrap());
    let place = f32::from(u16::try_from(scene.seed).unwrap());
    let fallen = scene.name == WITH_FALL && n >= FALL;
    let height = if fallen { 0.0 } else { STANDING };
    let parts = states(&header.body, height, per_step * time);
    // Two footsteps of eight steps, seven steps apart.
    let touches = n % 15 < 8 && scene.name != WITHOUT_FOOTSTEP;
    let feet = header.body.parts.iter().zip(&parts).enumerate();
    let contacts = feet
        .filter(|(_, (part, _))| touches && part.roles == Some(vec![Role::Foot]))
        .map(|(index, (_, state))| Contact {
            part: u32::try_from(index).unwrap(),
            other: ContactOther::Ground,
            point: state.position,
            normal: [0.0, 1.0, 0.0],
            impulse: 1.0,
        })
        .collect();
    Step {
        step: n,
        parts,
        targets: vec![
            motion_formats::episode::Target {
                angle: 0.0,
                velocity: 0.0,
            };
            header.body.axis_count()
        ],
        helper: HelperWrench {
            force: [0.0, force + place + time / 7.0, 0.0],
            torque: [0.0; 3],
        },
        contacts,
        rewards: vec![0.0; header.rewards.len()],
    }
}

/// The parts in the rest pose, moved by `z`, with the pelvis at `height`.
fn states(body: &Body, height: f32, z: f32) -> Vec<PartState> {
    let pelvis = body.pelvis().unwrap();
    let state = |(index, part): (usize, &Part)| {
        let [x, rest, _] = part.position;
        PartState {
            position: [x, if index == pelvis { height } else { rest }, z],
            rotation: [0.0, 0.0, 0.0, 1.0],
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        }
    };
    body.parts.iter().enumerate().map(state).collect()
}
