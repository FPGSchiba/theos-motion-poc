//! Checks on the real ACCAD "Male 2" files, which are never committed (G8): the joint map
//! `clips/accad-male2.map.ron` is derived again, and the heading of the punch in `clips/clips.ron`
//! is measured. Run them by hand, with `ACCAD_MALE2` set to the folder of the unpacked BVH files:
//!
//! ```text
//! cargo nextest run -p motion-import --test real --run-ignored only --no-capture
//! ```
//!
//! What gives each axis of the map (§5.2 of the phase spec):
//!
//! | Axis | From |
//! |---|---|
//! | `y` of chest, thighs and shins; `x` of upper arms, forearms and pelvis | the direction to the next bone in the skeleton |
//! | `y` of the upper arms, `x` of thighs and shins | the axis that elbow and knee bend about |
//! | `y` of the pelvis, `x` of the chest, both of head and feet | the actor standing upright and facing +Z |
//! | `y` of forearms and hands | the prototype, not checked: see [`elbows_and_knees_bend_about_the_axes_of_their_joints`] |

#![cfg(test)]

use std::path::PathBuf;

use glam::{DQuat, DVec3};
use motion_clips::rotation::{quat, vec3};
use motion_clips::{ClipSampler, part_states};
use motion_formats::body;
use motion_formats::clip::{Clip, Source};
use motion_import::list::ClipList;
use motion_import::map::JointMap;
use motion_import::shape::Play;
use motion_import::{ImportOptions, import, retarget};

const MAP: &str = include_str!("../../../clips/accad-male2.map.ron");
const LIST: &str = include_str!("../../../clips/clips.ron");
const HUMAN: &str = include_str!("../../../bodies/human.body.ron");

/// How far an axis of the map may be from the one derived here, in degrees.
const AXIS_TOLERANCE: f64 = 3.0;
/// How far `ankle_height` may be from the one measured here, in m.
const ANKLE_TOLERANCE: f64 = 0.005;
/// How far the heading of the list may be from the one measured here, in degrees.
const HEADING_TOLERANCE: f64 = 0.1;

/// The clips that show how elbows and knees bend: slow and fast legs, and a punch of either arm.
const BENDING: [&str; 5] = [
    "Male2_B3_Walk",
    "Male2_C3_Run",
    "Male2_E1_JabLeft",
    "Male2_E2_JabRight",
    "Male2_E4_CrossRight",
];

/// A file of the folder `ACCAD_MALE2` as a raw clip.
fn load(file: &str) -> Clip {
    let folder =
        std::env::var_os("ACCAD_MALE2").expect("ACCAD_MALE2 names the folder of the files");
    let path = PathBuf::from(folder).join(format!("{file}.bvh"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let options = ImportOptions {
        name: file.to_owned(),
        source: Source {
            title: file.to_owned(),
            url: "https://accad.osu.edu".to_owned(),
            licence: "CC-BY-3.0".to_owned(),
            file: None,
        },
        unit: 0.01,
    };
    import(&bytes, &options).expect("imports")
}

fn bone(clip: &Clip, name: &str) -> usize {
    clip.skeleton
        .iter()
        .position(|bone| bone.name == name)
        .unwrap_or_else(|| panic!("no bone {name}"))
}

/// Where a bone starts, seen from its parent and in the parent's axes: the direction of the parent.
fn offset(clip: &Clip, name: &str) -> DVec3 {
    vec3(clip.skeleton[bone(clip, name)].offset)
}

/// The rotations of a bone relative to its parent, frame by frame.
fn local(clip: &Clip, name: &str) -> Vec<DQuat> {
    let track = clip.joints.iter().find(|track| track.joint == name);
    let track = track.unwrap_or_else(|| panic!("no track {name}"));
    track.rotations.iter().map(|&q| quat(q)).collect()
}

/// Place and rotation of a bone in the world in one frame.
fn world(clip: &Clip, name: &str, frame: usize) -> (DVec3, DQuat) {
    match clip.skeleton[bone(clip, name)].parent.as_deref() {
        None => (
            vec3(clip.root.positions[frame]),
            quat(clip.root.rotations[frame]),
        ),
        Some(parent) => {
            let (at, turn) = world(clip, parent, frame);
            let here = local(clip, name)[frame];
            (at + turn * offset(clip, name), (turn * here).normalize())
        }
    }
}

fn degrees_between(a: DVec3, b: DVec3) -> f64 {
    libm::atan2(a.cross(b).length(), a.dot(b)).to_degrees()
}

/// `v` without its share along `along`: the map makes one axis square to the other in the same way.
fn square_to(v: DVec3, along: DVec3) -> DVec3 {
    v - along * (v.dot(along) / along.length_squared())
}

#[derive(Debug, Clone, Copy)]
enum Axis {
    X,
    Y,
}

/// An axis derived from the files, to be compared with the map.
struct Derived {
    part: &'static str,
    axis: Axis,
    direction: DVec3,
}

/// Prints every axis beside that of the map and fails when one is too far off.
fn compare(derived: &[Derived]) {
    let map = JointMap::load(MAP).expect("the committed map loads");
    let mut wrong = Vec::new();
    for Derived {
        part,
        axis,
        direction,
    } in derived
    {
        let entry = map.parts.iter().find(|entry| entry.part == *part);
        let entry = entry.unwrap_or_else(|| panic!("no entry for {part}"));
        let committed = DVec3::from(match axis {
            Axis::X => entry.x,
            Axis::Y => entry.y,
        });
        let off = degrees_between(committed, *direction);
        let d = direction.normalize();
        let line = format!(
            "{part} {axis:?}: derived ({:.3}, {:.3}, {:.3}), map {committed:.3}, {off:.1}° apart",
            d.x, d.y, d.z
        );
        println!("{line}");
        if off > AXIS_TOLERANCE {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "too far off:\n{}", wrong.join("\n"));
}

/// The part's own long axis lies along its bone, that is, toward the next bone.
///
/// This is all that is checked of the forearms. The hands have only an end site after them, which an
/// import leaves out, so they have the axes of the forearms.
#[test]
#[ignore = "needs the ACCAD Male 2 files; set ACCAD_MALE2 to their folder"]
fn bones_point_along_their_parts() {
    let clip = load("Male2_A1_Stand");
    let along = |part, axis, next: &str, sign: f64| Derived {
        part,
        axis,
        direction: offset(&clip, next) * sign,
    };
    compare(&[
        Derived {
            part: "pelvis",
            axis: Axis::X,
            direction: offset(&clip, "LeftUpLeg") - offset(&clip, "RightUpLeg"),
        },
        along("chest", Axis::Y, "Neck", 1.0),
        along("left_upper_arm", Axis::X, "LeftForeArm", 1.0),
        along("left_forearm", Axis::X, "LeftHand", 1.0),
        along("right_upper_arm", Axis::X, "RightForeArm", -1.0),
        along("right_forearm", Axis::X, "RightHand", -1.0),
        along("left_thigh", Axis::Y, "LeftLeg", -1.0),
        along("left_shin", Axis::Y, "LeftFoot", -1.0),
        along("right_thigh", Axis::Y, "RightLeg", -1.0),
        along("right_shin", Axis::Y, "RightFoot", -1.0),
    ]);
    let map = JointMap::load(MAP).expect("the committed map loads");
    let axes = |part: &str| {
        let entry = map.parts.iter().find(|entry| entry.part == part);
        entry.map(|entry| (entry.x, entry.y))
    };
    assert_eq!(axes("left_hand"), axes("left_forearm"));
    assert_eq!(axes("right_hand"), axes("right_forearm"));
}

/// The axis a hinge bends about, in the axes of the bone above it and of the bone below it.
///
/// Bone above and bone below lie in one plane; the joint bends about the normal of that plane, and
/// a twist of the lower bone about itself does not move it. The normal is as long as the sine of
/// the bend, so a frame counts the more, the further the joint is bent. Every clip counts the same.
fn hinge(clips: &[Clip], below: &str, end: &str) -> (DVec3, DVec3) {
    let sums = clips.iter().map(|clip| {
        let upper = offset(clip, below).normalize();
        let lower = offset(clip, end).normalize();
        let turns = local(clip, below);
        let share = 1.0 / f64::from(u32::try_from(turns.len()).expect("a few frames"));
        turns
            .iter()
            .map(|&turn| {
                let normal = upper.cross(turn * lower) * share;
                (normal, turn.inverse() * normal)
            })
            .fold((DVec3::ZERO, DVec3::ZERO), |sum, n| {
                (sum.0 + n.0, sum.1 + n.1)
            })
    });
    sums.fold((DVec3::ZERO, DVec3::ZERO), |sum, n| {
        (sum.0 + n.0, sum.1 + n.1)
    })
}

/// Prints a derived `y` beside that of the map, without a limit.
fn print_roll(part: &str, derived: DVec3) {
    let map = JointMap::load(MAP).expect("the committed map loads");
    let entry = map.parts.iter().find(|entry| entry.part == part);
    let committed = DVec3::from(entry.expect("an entry of the map").y);
    println!(
        "{part} Y (not checked): derived {:.3}, map {committed:.3}, {:.1}° apart",
        derived.normalize(),
        degrees_between(committed, derived)
    );
}

/// Elbows bend about Y and knees about X, as the body's one-axis joints do.
///
/// In our T-pose the left forearm bends forward about -Y, the right one about +Y, and both shins
/// bend backward about +X.
///
/// The `y` of both forearms and both hands is the prototype's and is not checked, only printed
/// beside the one derived here: the forearm twists about itself, which scatters the derived roll
/// (in nine of ten files 5 to 31° from the map on the left, 16 to 48° on the right). That `y` decides how much twist the
/// command reports as dropped and hardly touches the motion: 20° more roll turned no joint of the
/// two clips of the list by more than 1.6°.
#[test]
#[ignore = "needs the ACCAD Male 2 files; set ACCAD_MALE2 to their folder"]
fn elbows_and_knees_bend_about_the_axes_of_their_joints() {
    let clips = BENDING.map(load);
    let (left_elbow, left_forearm) = hinge(&clips, "LeftForeArm", "LeftHand");
    let (right_elbow, right_forearm) = hinge(&clips, "RightForeArm", "RightHand");
    let (left_thigh, left_shin) = hinge(&clips, "LeftLeg", "LeftFoot");
    let (right_thigh, right_shin) = hinge(&clips, "RightLeg", "RightFoot");
    print_roll("left_forearm", -left_forearm);
    print_roll("right_forearm", right_forearm);
    let is = |part, axis, direction| Derived {
        part,
        axis,
        direction,
    };
    compare(&[
        is("left_upper_arm", Axis::Y, -left_elbow),
        is("right_upper_arm", Axis::Y, right_elbow),
        is("left_thigh", Axis::X, left_thigh),
        is("left_shin", Axis::X, left_shin),
        is("right_thigh", Axis::X, right_thigh),
        is("right_shin", Axis::X, right_shin),
    ]);
}

/// In the first frame of `Male2_A1_Stand` the actor stands upright, looks ahead and has both feet
/// flat, facing the +Z of the recording: up is Y and left is X for the parts that no bone gives.
/// (The hip line is about 5° off that heading, so how far these parts are turned about the
/// vertical is known only that well.) The ankles are measured over the whole take.
#[test]
#[ignore = "needs the ACCAD Male 2 files; set ACCAD_MALE2 to their folder"]
fn the_standing_actor_gives_the_upright_axes_and_the_ankle_height() {
    let clip = load("Male2_A1_Stand");
    let seen = |bone: &str, direction: DVec3| world(&clip, bone, 0).1.inverse() * direction;
    let is = |part, axis, direction| Derived {
        part,
        axis,
        direction,
    };
    let hips = offset(&clip, "LeftUpLeg") - offset(&clip, "RightUpLeg");
    compare(&[
        is("pelvis", Axis::Y, square_to(seen("Hips", DVec3::Y), hips)),
        is(
            "chest",
            Axis::X,
            square_to(seen("Spine1", DVec3::X), offset(&clip, "Neck")),
        ),
        is("head", Axis::X, seen("Head", DVec3::X)),
        is("head", Axis::Y, seen("Head", DVec3::Y)),
        is("left_foot", Axis::X, seen("LeftFoot", DVec3::X)),
        is("left_foot", Axis::Y, seen("LeftFoot", DVec3::Y)),
        is("right_foot", Axis::X, seen("RightFoot", DVec3::X)),
        is("right_foot", Axis::Y, seen("RightFoot", DVec3::Y)),
    ]);

    let frames = clip.frames();
    let heights = (0..frames)
        .flat_map(|frame| ["LeftFoot", "RightFoot"].map(|foot| world(&clip, foot, frame).0.y));
    let ankle = heights.sum::<f64>() / f64::from(u32::try_from(2 * frames).expect("a few frames"));
    let map = JointMap::load(MAP).expect("the committed map loads");
    println!("ankle: measured {ankle:.4} m, map {} m", map.ankle_height);
    assert!((ankle - map.ankle_height).abs() < ANKLE_TOLERANCE);
}

/// The heading of the punch is the level direction of the right fist's velocity at its peak speed,
/// on the curve of the retargeted clip and before it is turned.
#[test]
#[ignore = "needs the ACCAD Male 2 files; set ACCAD_MALE2 to their folder"]
fn the_heading_of_the_punch() {
    const PER_SECOND: u32 = 1920;
    let list = ClipList::load(LIST).expect("the committed list loads");
    let entry = list.clips.iter().find(|clip| clip.name == "cross_right");
    let entry = entry.expect("the list has the punch");
    let Play::Once { heading } = entry.play else {
        panic!("the punch plays once");
    };
    let member = entry.member.as_deref().expect("a file of the zip");
    let body = body::load(HUMAN).expect("the human body loads");
    let map = JointMap::load(MAP).expect("the committed map loads");
    let raw = load(member.trim_end_matches(".bvh"));
    let clip = retarget(&raw, &map, &body).expect("retargets").clip;
    let sampler = ClipSampler::new(&clip, &body).expect("samples");
    let fist = body.part_index("right_hand").expect("a right hand");
    let (seconds, velocity) = (0..)
        .map(|step| f64::from(step) / f64::from(PER_SECOND))
        .map_while(|seconds| Some((seconds, sampler.sample(seconds)?)))
        .map(|(seconds, pose)| {
            let states = part_states(&body, &pose).expect("the pose fits");
            (seconds, vec3(states[fist].velocity))
        })
        .max_by(|a, b| a.1.length().total_cmp(&b.1.length()))
        .expect("the clip has a pose");
    let measured = libm::atan2(velocity.x, velocity.z).to_degrees();
    println!(
        "right fist: {:.2} m/s at {seconds:.4} s, heading {measured:.2}°, list {heading:.2}°",
        velocity.length()
    );
    // §3.2 of the phase spec: 7.56 m/s for the actor.
    assert!((velocity.length() - 7.56).abs() < 0.4);
    assert!((measured - heading).abs() < HEADING_TOLERANCE);
}
