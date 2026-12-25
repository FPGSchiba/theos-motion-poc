//! What the tests of the sampler share: the stand-in body and clips built in code on it.
//!
//! Every clip here is synthetic: its motion is a formula, not captured motion.

use glam::{DQuat, DVec3};
use motion_clips::rotation::{array, exp};
use motion_formats::body::{self, Body};
use motion_formats::clip::{Bone, Clip, JointTrack, RootTrack, Source};
use motion_formats::{FormatName, FormatVersion};

/// The pelvis height of the stand-in body, in m.
pub const PELVIS_Y: f64 = 0.97;

/// The stand-in human body of `tests/fixtures/standin.body.ron`.
pub fn standin() -> Body {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/standin.body.ron"
    ))
    .expect("the fixture is there");
    body::load(&text).expect("the stand-in body is valid")
}

/// A small count as a number.
pub fn float(count: usize) -> f64 {
    f64::from(u32::try_from(count).expect("a small count"))
}

/// How a test clip moves.
pub struct Motion<'a> {
    pub rate: f32,
    pub frames: usize,
    pub cyclic: bool,
    /// The joints that have a track, by the name of their child part.
    pub tracked: &'a [&'a str],
    pub position: &'a dyn Fn(f64) -> DVec3,
    pub root: &'a dyn Fn(f64) -> DQuat,
    pub joint: &'a dyn Fn(&str, f64) -> DQuat,
    /// Negates the quaternions of odd frames, which is the same rotation.
    pub flip_odd: bool,
}

impl<'a> Motion<'a> {
    /// A motion at rest: nothing moves, nothing is tracked.
    pub fn still(rate: f32, frames: usize) -> Motion<'a> {
        Motion {
            rate,
            frames,
            cyclic: false,
            tracked: &[],
            position: &|_| DVec3::new(0.0, PELVIS_Y, 0.0),
            root: &|_| DQuat::IDENTITY,
            joint: &|_, _| DQuat::IDENTITY,
            flip_odd: false,
        }
    }
}

/// A `[x, y, z]` of a file from a vector.
fn point(v: DVec3) -> [f32; 3] {
    motion_clips::rotation::array3(v)
}

/// The retargeted clip of `motion` for `body`.
pub fn clip(body: &Body, motion: &Motion<'_>) -> Clip {
    let rate = f64::from(motion.rate);
    let times: Vec<f64> = (0..motion.frames).map(|k| float(k) / rate).collect();
    let signed = |k: usize, q: DQuat| {
        let a = array(q);
        if motion.flip_odd && k % 2 == 1 {
            a.map(|x| -x)
        } else {
            a
        }
    };
    Clip {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "test".to_owned(),
        source: Source {
            title: "synthetic".to_owned(),
            url: "https://example.invalid/synthetic".to_owned(),
            licence: "CC0-1.0".to_owned(),
            file: None,
        },
        rate: motion.rate,
        body: Some(body.name.clone()),
        cyclic: motion.cyclic,
        skeleton: skeleton(body),
        root: RootTrack {
            positions: times.iter().map(|&t| point((motion.position)(t))).collect(),
            rotations: times
                .iter()
                .enumerate()
                .map(|(k, &t)| signed(k, (motion.root)(t)))
                .collect(),
        },
        joints: motion
            .tracked
            .iter()
            .map(|name| JointTrack {
                joint: (*name).to_owned(),
                rotations: times
                    .iter()
                    .enumerate()
                    .map(|(k, &t)| signed(k, (motion.joint)(name, t)))
                    .collect(),
            })
            .collect(),
    }
}

/// The skeleton of the body: one bone per part, offsets from the parent's place.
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

/// The place of the first axis of `joint` in the list of all axes.
pub fn first_axis(body: &Body, joint: &str) -> usize {
    body.joints
        .iter()
        .take_while(|j| j.name != joint)
        .map(|j| j.axes.len())
        .sum()
}

/// A rotation that wobbles about all three axes with different sines.
pub fn wobble(t: f64, amplitude: [f64; 3], frequency: [f64; 3]) -> DQuat {
    exp(DVec3::new(
        amplitude[0] * (frequency[0] * t).sin(),
        amplitude[1] * (frequency[1] * t + 1.0).sin(),
        amplitude[2] * (frequency[2] * t + 2.0).sin(),
    ))
}

/// Whether two rotations of a file are the same one, with `q` and `-q` alike.
pub fn same_rotation(a: [f32; 4], b: [f32; 4], tolerance: f32) -> bool {
    let close = |sign: f32| {
        a.iter()
            .zip(&b)
            .all(|(x, y)| (x - sign * y).abs() <= tolerance)
    };
    close(1.0) || close(-1.0)
}
