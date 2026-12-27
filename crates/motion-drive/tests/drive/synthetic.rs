//! A stand-in for motion data: the human body, a walk, a punch and a scene, built in code.
//!
//! Everything here is synthetic: a clip's motion is a formula, not captured motion, and no
//! file of `data/` is needed. This file does not depend on the rest of the test binary, since
//! the tests of `motion-cli` include it with `#[path]`; it finds the body through
//! `CARGO_MANIFEST_DIR`, which is then the folder of that crate.

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use glam::{DQuat, DVec3};
use motion_clips::rotation::{about_y, array, array3, exp};
use motion_formats::body::{self, Body};
use motion_formats::clip::{self, Bone, Clip, JointTrack, RootTrack, Source};
use motion_formats::scene::{self, Scene};
use motion_formats::{FormatName, FormatVersion};

/// The height of the pelvis in the rest pose and the mean of the walk, in m.
pub const PELVIS_Y: f64 = 0.97;

/// The folder of the bodies of the repository.
fn bodies() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bodies")
}

/// The human body of the repository, `bodies/human.body.ron`.
pub fn human() -> Body {
    let text = std::fs::read_to_string(bodies().join("human.body.ron")).expect("the body is there");
    body::load(&text).expect("the human body is valid")
}

/// The root of the repository, where the body of a scene is found.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A frame count or index as a number.
fn float(count: usize) -> f64 {
    f64::from(u32::try_from(count).expect("a small count"))
}

/// `3x² - 2x³` for `x` between 0 and 1, held at 0 before and at 1 after.
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A rotation of `angle` about the X axis.
fn about_x(angle: f64) -> DQuat {
    exp(DVec3::new(angle, 0.0, 0.0))
}

/// A rotation of `angle` about the Y axis.
fn about_y_of(angle: f64) -> DQuat {
    about_y(angle)
}

/// The bones of `body`: one per part, with offsets from the parent's place.
fn skeleton(body: &Body) -> Vec<Bone> {
    let place = |part: &str| {
        body.parent_joint(part).map_or_else(
            || body.parts[body.part_index(part).expect("a part")].position,
            |joint| joint.anchor,
        )
    };
    body.parts
        .iter()
        .map(|part| {
            let parent = body.parent_joint(&part.name).map(|j| j.parent.clone());
            let here = place(&part.name);
            let offset = parent.as_deref().map_or(here, |p| {
                let there = place(p);
                [here[0] - there[0], here[1] - there[1], here[2] - there[2]]
            });
            Bone {
                name: part.name.clone(),
                parent,
                offset,
            }
        })
        .collect()
}

/// How a synthetic clip moves: the formulas of its root and of the joints it tracks.
struct Motion<'a> {
    name: &'a str,
    frames: usize,
    cyclic: bool,
    /// The joints that have a track, by the name of their child part.
    tracked: &'a [&'a str],
    position: &'a dyn Fn(f64) -> DVec3,
    root: &'a dyn Fn(f64) -> DQuat,
    joint: &'a dyn Fn(&str, f64) -> DQuat,
}

/// The clip of `motion` at 60 frames/s, retargeted to `body`.
fn clip_of(body: &Body, motion: &Motion<'_>) -> Clip {
    let times: Vec<f64> = (0..motion.frames).map(|k| float(k) / 60.0).collect();
    Clip {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: motion.name.to_owned(),
        source: Source {
            title: "synthetic".to_owned(),
            url: "https://example.invalid/synthetic".to_owned(),
            licence: "CC0-1.0".to_owned(),
            file: None,
        },
        rate: 60.0,
        body: Some(body.name.clone()),
        cyclic: motion.cyclic,
        skeleton: skeleton(body),
        root: RootTrack {
            positions: times
                .iter()
                .map(|&t| array3((motion.position)(t)))
                .collect(),
            rotations: times.iter().map(|&t| array((motion.root)(t))).collect(),
        },
        joints: motion
            .tracked
            .iter()
            .map(|name| JointTrack {
                joint: (*name).to_owned(),
                rotations: times
                    .iter()
                    .map(|&t| array((motion.joint)(name, t)))
                    .collect(),
            })
            .collect(),
    }
}

/// A synthetic walk, cyclic: one cycle of 1 s that moves the pelvis 1.2 m along +Z, at a height of
/// 0.97 m that bobs by ±2 cm. Thighs, shins and upper arms swing, the two sides in opposite phase.
pub fn walk(body: &Body) -> Clip {
    let left = |name: &str| name.starts_with("left");
    let joint = |name: &str, t: f64| {
        let phase = TAU * t;
        let side = if left(name) { 1.0 } else { -1.0 };
        match name {
            "left_thigh" | "right_thigh" => about_x(0.4 * side * phase.sin()),
            // The knee only bends, and bends most while the leg swings through.
            "left_shin" | "right_shin" => about_x(0.45 * (1.0 + (phase + 0.5 * side).sin())),
            // The arms swing about the vertical axis, against the leg of their side.
            _ => about_y_of(-0.3 * phase.sin()),
        }
    };
    clip_of(
        body,
        &Motion {
            name: "synthetic walk",
            frames: 61,
            cyclic: true,
            tracked: &[
                "left_thigh",
                "left_shin",
                "left_upper_arm",
                "right_thigh",
                "right_shin",
                "right_upper_arm",
            ],
            position: &|t| DVec3::new(0.0, PELVIS_Y + 0.02 * (2.0 * TAU * t).sin(), 1.2 * t),
            root: &|_| DQuat::IDENTITY,
            joint: &joint,
        },
    )
}

/// A synthetic punch with the right hand, not cyclic, 1.2 s: the pelvis yaws by −0.6 rad, the chest
/// turns by 0.9 rad against it, and the right arm extends fastest at 0.6 s, so that the hand moves
/// forward (+Z) with a speed of 5 to 9 m/s relative to the pelvis. No joint turns by more than
/// 0.25 rad in a step of 1/60 s.
pub fn punch(body: &Body) -> Clip {
    let joint = |name: &str, t: f64| {
        let turn = smooth((t - 0.2) / 0.6);
        let reach = smooth((t - 0.48) / 0.24);
        match name {
            "chest" => about_y_of(0.9 * turn),
            // The upper arm stays near forward; the elbow opens from the guard to straight.
            "right_upper_arm" => about_y_of(1.5 - 0.3 * reach),
            "right_forearm" => about_y_of(2.3 * (1.0 - reach)),
            _ => DQuat::IDENTITY,
        }
    };
    clip_of(
        body,
        &Motion {
            name: "synthetic punch",
            frames: 73,
            cyclic: false,
            tracked: &["chest", "right_upper_arm", "right_forearm"],
            position: &|_| DVec3::new(0.0, PELVIS_Y, 0.0),
            root: &|t| about_y_of(-0.6 * smooth((t - 0.2) / 0.6)),
            joint: &joint,
        },
    )
}

/// A synthetic punch with the right hand from a guard, not cyclic, 2.4 s. Up to frame 32 the doll
/// stands still with the elbow bent; from frame 32 to 42 the right arm extends, so that the hand is
/// fastest at frame 37, with 5 to 9 m/s relative to the pelvis; from 1.0 to 1.5 s it goes back into the
/// guard and stands still again. No joint turns by more than 0.25 rad in a step of 1/60 s.
pub fn guard_punch(body: &Body) -> Clip {
    let joint = |name: &str, t: f64| {
        let reach = smooth((t * 60.0 - 32.0) / 10.0) - smooth((t - 1.0) / 0.5);
        match name {
            // The upper arm stays near forward; the elbow opens from the guard to nearly straight.
            "right_upper_arm" => about_y_of(1.5 - 0.3 * reach),
            "right_forearm" => about_y_of(1.9 - 1.65 * reach),
            _ => DQuat::IDENTITY,
        }
    };
    clip_of(
        body,
        &Motion {
            name: "synthetic guard punch",
            frames: 145,
            cyclic: false,
            tracked: &["right_upper_arm", "right_forearm"],
            position: &|_| DVec3::new(0.0, PELVIS_Y, 0.0),
            root: &|_| DQuat::IDENTITY,
            joint: &joint,
        },
    )
}

/// The first clip of `walk_scene`, relative to the data folder.
pub const WALK_FILE: &str = "clips/walk.clip.json";

/// A scene of the human body that plays the synthetic walk from step 0, starting in its pose, on
/// flat ground, with the helper of the spec (§5.7, step 1): the hips at 0.95 m, a lift of 10000 N/m
/// with damping 1000, at most 500 N up, 400 N sideways and 400 N·m upright.
pub fn walk_scene() -> Scene {
    let text = format!(
        "(format: \"scene\", version: 2, name: \"synthetic walk\", \
         body: \"bodies/human.body.ron\", ground: Flat(friction: 0.8), \
         start: (position: (0.0, 0.0), yaw: 0.0, pose: Clip), \
         clips: [(file: \"{WALK_FILE}\", start_step: 0)], \
         helper: (hip_height: 0.95, stiffness: 10000.0, damping: 1000.0, \
         side_stiffness: 2000.0, side_damping: 200.0, upright_stiffness: 1000.0, \
         upright_damping: 20.0, max_up_force: 500.0, max_side_force: 400.0, \
         max_upright_torque: 400.0), seed: 1, steps: 600)"
    );
    scene::load(&text).expect("a valid scene")
}

/// A temporary data folder with a space in its name, which holds clips as files.
pub struct Data {
    dir: tempfile::TempDir,
}

impl Data {
    /// A folder with the `clips`, each written to its path below the folder.
    pub fn holding(clips: &[(&str, &Clip)]) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("motion data ")
            .tempdir()
            .expect("a temporary folder");
        for (file, clip) in clips {
            let path = dir.path().join(file);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder is made");
            std::fs::write(path, clip::save(clip).expect("a valid clip")).expect("a file");
        }
        Self { dir }
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        self.dir.path()
    }
}
