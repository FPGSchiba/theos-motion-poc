//! Synthetic motion for the shaping and playing tests: targets of the stand-in body, and BVH text
//! of a walk and a punch. Every number is made up; nothing here is captured motion.

use std::f64::consts::TAU;
use std::fmt::Write;

use glam::DVec3;
use motion_clips::rotation::{exp, vec3};
use motion_formats::body::Body;
use motion_formats::clip::Clip;
use motion_import::bvh::{ImportOptions, import};
use motion_import::map::{JointMap, PartMap};
use motion_import::retarget::retarget;
use motion_import::shape::{Play, cut, place};

use crate::rig::{Rig, Target, standin};
use crate::support;

/// The height of the stand-in's ankle joints above the ground, which is also the source's.
pub const ANKLE: f64 = 0.08;
/// Intervals of the walk target: one cycle at 30 frames/s lasts one second.
pub const INTERVALS: usize = 30;

/// A small whole number as `f64`.
pub fn num(n: usize) -> f64 {
    f64::from(u32::try_from(n).expect("a small number"))
}

/// The retargeted clip of a target, on the stand-in body.
pub fn retargeted(target: &Target) -> Clip {
    let rig = Rig::new(standin());
    retarget(&rig.clip(target), &rig.map(ANKLE), &rig.body)
        .expect("retargets")
        .clip
}

/// The index of a joint of the body.
pub fn joint_index(body: &Body, name: &str) -> usize {
    body.joints
        .iter()
        .position(|j| j.name == name)
        .expect("a joint of the body")
}

/// How far a walk target is from closing its loop.
#[derive(Clone, Copy)]
pub struct Gaps {
    /// The left shoulder, in degrees.
    pub joint: f64,
    /// The root's rotation about Y (its heading), in degrees.
    pub root: f64,
    /// The root's height, in m.
    pub height: f64,
}

impl Gaps {
    pub const NONE: Self = Self {
        joint: 0.0,
        root: 0.0,
        height: 0.0,
    };
}

/// A walk of one cycle: 31 frames whose joints repeat, plus the drift of `gaps`; the pelvis goes 1.1 m
/// forward and 0.4 m to the side.
pub fn walk_target(body: &Body, gaps: Gaps) -> Target {
    let frames = INTERVALS + 1;
    let shoulder = joint_index(body, "left_shoulder");
    let mut target = Target::at_rest(body, frames);
    for k in 0..frames {
        let s = num(k) / num(INTERVALS);
        target.positions[k] = DVec3::new(
            0.4 * s,
            0.97 + 0.02 * libm::sin(2.0 * TAU * s) + gaps.height * s,
            1.1 * s,
        );
        target.rotations[k] = exp(DVec3::Y * (gaps.root.to_radians() * s))
            * exp(DVec3::X * (0.05 * libm::sin(TAU * s)));
        for (j, joint) in body.joints.iter().enumerate() {
            let mut v = DVec3::ZERO;
            for (a, axis) in joint.axes.iter().enumerate() {
                v[axis.axis.index()] = 0.25 * libm::sin(TAU * s + num(j * 3 + a));
            }
            target.joints[k][j] = exp(v);
        }
        target.joints[k][shoulder] *= exp(DVec3::X * (gaps.joint.to_radians() * s));
    }
    target
}

/// Angles about x, y, z, in degrees.
pub type Angles = [f64; 3];

/// The motion of a BVH of the stand-in body: the root's place and angles, and every other bone's
/// angles, per frame.
pub struct Motion<'a> {
    pub frames: usize,
    pub root: &'a dyn Fn(usize) -> ([f64; 3], Angles),
    pub joint: &'a dyn Fn(usize, &str) -> Angles,
}

fn origin(body: &Body, part: &str) -> DVec3 {
    body.parent_joint(part).map_or_else(
        || {
            body.part_index(part)
                .map_or(DVec3::ZERO, |i| vec3(body.parts[i].position))
        },
        |j| vec3(j.anchor),
    )
}

fn bone(
    out: &mut String,
    order: &mut Vec<String>,
    body: &Body,
    part: &str,
    parent: Option<&str>,
    depth: usize,
) {
    let pad = "  ".repeat(depth);
    let offset = parent.map_or_else(
        || origin(body, part),
        |p| origin(body, part) - origin(body, p),
    );
    let (keyword, channels) = if parent.is_none() {
        (
            "ROOT",
            "6 Xposition Yposition Zposition Zrotation Xrotation Yrotation",
        )
    } else {
        ("JOINT", "3 Zrotation Xrotation Yrotation")
    };
    writeln!(
        out,
        "{pad}{keyword} {part}\n{pad}{{\n{pad}  OFFSET {:.5} {:.5} {:.5}\n{pad}  CHANNELS {channels}",
        offset.x, offset.y, offset.z
    )
    .expect("writing to a string");
    order.push(part.to_string());
    let children: Vec<&str> = body
        .joints
        .iter()
        .filter(|j| j.parent == part)
        .map(|j| j.child.as_str())
        .collect();
    if children.is_empty() {
        writeln!(
            out,
            "{pad}  End Site\n{pad}  {{\n{pad}    OFFSET 0.0 0.05 0.0\n{pad}  }}"
        )
        .expect("writing to a string");
    }
    for child in children {
        bone(out, order, body, child, Some(part), depth + 1);
    }
    writeln!(out, "{pad}}}").expect("writing to a string");
}

/// The BVH text of the stand-in body that does `motion`; the bones are named like the parts and
/// the unit is the metre.
pub fn text(body: &Body, motion: &Motion<'_>) -> String {
    let pelvis = body.pelvis().expect("a pelvis");
    let mut out = String::from("HIERARCHY\n");
    let mut order = Vec::new();
    bone(
        &mut out,
        &mut order,
        body,
        &body.parts[pelvis].name,
        None,
        0,
    );
    writeln!(
        out,
        "MOTION\nFrames: {}\nFrame Time: 0.0333333",
        motion.frames
    )
    .expect("writing to a string");
    for k in 0..motion.frames {
        let (place, angles) = (motion.root)(k);
        let mut row = vec![
            place[0], place[1], place[2], angles[2], angles[0], angles[1],
        ];
        for part in &order[1..] {
            let a = (motion.joint)(k, part);
            row.extend([a[2], a[0], a[1]]);
        }
        let cells: Vec<String> = row.iter().map(|v| format!("{v:.5}")).collect();
        writeln!(out, "{}", cells.join(" ")).expect("writing to a string");
    }
    out
}

/// The joint map of the stand-in: every bone is turned like its part.
pub fn map(body: &Body) -> JointMap {
    JointMap {
        version: 1,
        ankle_height: ANKLE,
        parts: body
            .parts
            .iter()
            .map(|p| PartMap {
                part: p.name.clone(),
                bone: p.name.clone(),
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
            })
            .collect(),
    }
}

/// The frames of the walk file that the cut keeps: 30 frames, one cycle of 29 intervals.
pub const WALK_CUT: (Option<usize>, Option<usize>) = (Some(4), Some(33));

/// The walk of [`walk_text_of`] on the stand-in.
pub fn walk_text() -> String {
    walk_text_of(&standin())
}

/// A walk of 40 frames; frames 4 to 33 are one cycle that is nearly closed, going forward and a
/// little to the side.
pub fn walk_text_of(body: &Body) -> String {
    let phase = |k: usize| (num(k) - 4.0) / 29.0;
    let root = |k: usize| {
        let (p, kf) = (phase(k), num(k));
        (
            [
                0.004 * kf,
                0.97 + 0.02 * libm::sin(2.0 * TAU * p) + 0.004 * p,
                0.045 * kf,
            ],
            [
                2.0 * libm::sin(2.0 * TAU * p),
                2.0 * p,
                1.5 * libm::sin(TAU * p),
            ],
        )
    };
    let joint = |k: usize, name: &str| -> Angles {
        let p = phase(k);
        let w = libm::sin(TAU * p);
        match name {
            "left_hip" => [-20.0 + 18.0 * w, 3.0 * w, 2.0],
            "right_hip" => [-20.0 - 18.0 * w, -3.0 * w, -2.0],
            "left_knee" => [25.0 + 10.0 * w + 1.5 * p, 0.0, 0.0],
            "right_knee" => [25.0 - 10.0 * w, 0.0, 0.0],
            "left_ankle" | "right_ankle" => [5.0 * w, 0.0, 0.0],
            "left_shoulder" => [-15.0 * w, 0.0, -10.0],
            "right_shoulder" => [15.0 * w, 0.0, 10.0],
            "left_elbow" => [0.0, -30.0, 0.0],
            "right_elbow" => [0.0, 30.0, 0.0],
            "spine" => [3.0 * w, 4.0 * w, 0.0],
            _ => [0.0; 3],
        }
    };
    text(
        body,
        &Motion {
            frames: 40,
            root: &root,
            joint: &|k, part| match part {
                // The motion is written by the name of the joint; the BVH names its bones by part.
                "left_thigh" => joint(k, "left_hip"),
                "right_thigh" => joint(k, "right_hip"),
                "left_shin" => joint(k, "left_knee"),
                "right_shin" => joint(k, "right_knee"),
                "left_foot" => joint(k, "left_ankle"),
                "right_foot" => joint(k, "right_ankle"),
                "left_upper_arm" => joint(k, "left_shoulder"),
                "right_upper_arm" => joint(k, "right_shoulder"),
                "left_forearm" => joint(k, "left_elbow"),
                "right_forearm" => joint(k, "right_elbow"),
                "chest" => joint(k, "spine"),
                _ => [0.0; 3],
            },
        },
    )
}

/// The punch of [`punch_text_of`] on the stand-in.
pub fn punch_text() -> String {
    punch_text_of(&standin())
}

/// A punch of 30 frames: the right arm swings 90 degrees about Y out to the front and back, the
/// rest stands still.
pub fn punch_text_of(body: &Body) -> String {
    let swing = |k: usize| {
        let s = libm::sin(0.5 * TAU * num(k) / 29.0);
        90.0 * s * s
    };
    text(
        body,
        &Motion {
            frames: 30,
            root: &|_| ([0.0, 0.97, 0.0], [0.0; 3]),
            joint: &|k, part| {
                if part == "right_upper_arm" {
                    [0.0, swing(k), 0.0]
                } else {
                    [0.0; 3]
                }
            },
        },
    )
}

/// A BVH text through import, cut, retarget and place, on the stand-in.
pub fn run(text: &str, range: (Option<usize>, Option<usize>), play: &Play) -> Clip {
    run_on(&standin(), text, range, play)
}

/// A BVH text of `body` through import, cut, retarget and place, on that body.
pub fn run_on(body: &Body, text: &str, range: (Option<usize>, Option<usize>), play: &Play) -> Clip {
    let raw = import(
        text.as_bytes(),
        &ImportOptions {
            unit: 1.0,
            ..support::options()
        },
    )
    .expect("imports");
    let cut = cut(&raw, range.0, range.1).expect("cuts");
    let retargeted = retarget(&cut, &map(body), body).expect("retargets");
    place(&retargeted.clip, body, play).expect("places")
}
