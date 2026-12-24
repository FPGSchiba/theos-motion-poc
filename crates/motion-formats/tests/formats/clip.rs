//! The clip format: the example loads, and each rejection of §6.2 names its path. Most tests change
//! the loaded example in one place and compare the paths of the problems.

use motion_formats::clip::{self, Clip};

use crate::support::{change, example, parse_path, paths};

const EXAMPLE: &str = "step.clip.json";

/// The example as text.
fn step() -> String {
    example(EXAMPLE)
}

/// The example as a value.
pub fn step_clip() -> Clip {
    clip::load(&step()).expect("the example loads")
}

/// The paths of the problems of a clip.
fn problems(clip: &Clip) -> Vec<String> {
    paths(clip::validate(clip))
}

/// The paths of the problems of the example after `edit`.
fn after(edit: impl FnOnce(&mut Clip)) -> Vec<String> {
    let mut clip = step_clip();
    edit(&mut clip);
    problems(&clip)
}

fn none() -> Vec<String> {
    Vec::new()
}

/// `a · b` of two quaternions `[x, y, z, w]`.
fn mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// A turn of `angle` rad about the x axis.
fn about_x(angle: f32) -> [f32; 4] {
    [(angle / 2.0).sin(), 0.0, 0.0, (angle / 2.0).cos()]
}

fn about_y(angle: f32) -> [f32; 4] {
    [0.0, (angle / 2.0).sin(), 0.0, (angle / 2.0).cos()]
}

// AC: MP-01.2, MP-01.8
#[test]
fn the_example_loads_and_has_the_documented_shape() {
    let clip = step_clip();
    assert_eq!(clip.frames(), 4);
    assert!((clip.duration() - 0.1).abs() < 1e-6);
    assert!(clip.cyclic);
    assert_eq!(clip.body.as_deref(), Some("doll"));
    assert_eq!(clip.skeleton.len(), 5);
    assert_eq!(clip.joints.len(), 3);
    assert_eq!(clip.source.licence, "CC0-1.0");
    assert!(clip.source.file.is_some());
}

// AC: MP-01.2, MP-01.8
#[test]
fn the_example_cycle_moves_half_a_metre_forward_and_turns_by_a_fifth_of_a_radian() {
    let clip = step_clip();
    let (first, last) = (clip.root.positions[0], clip.root.positions[3]);
    assert!((last[2] - first[2] - 0.5).abs() < 1e-6);
    let (a, b) = (clip.root.rotations[0], clip.root.rotations[3]);
    // The turn is the y part of last · inverse(first); half the angle is its sine.
    let turn = mul(b, [-a[0], -a[1], -a[2], a[3]]);
    assert!((turn[1] - (0.2f32 / 2.0).sin()).abs() < 1e-5, "{turn:?}");
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_clip_survives_saving_as_compact_json() {
    let clip = step_clip();
    let text = clip::save(&clip).expect("the example saves");
    assert!(!text.contains('\n') && !text.contains(": "), "{text}");
    assert_eq!(clip::load(&text).expect("the text loads"), clip);
}

// AC: MP-01.2, MP-01.8
#[test]
fn an_unknown_key_is_rejected_where_it_stands() {
    let text = step();
    let at = |from: &str, to: &str| parse_path(clip::load(&change(&text, from, to)).map(|_| ()));
    assert_eq!(
        at("\"rate\": 30.0,", "\"rate\": 30.0, \"extra\": 1,"),
        "extra"
    );
    assert_eq!(
        at(
            "\"licence\": \"CC0-1.0\",",
            "\"licence\": \"CC0-1.0\", \"extra\": 1,"
        ),
        "source.extra"
    );
    assert_eq!(
        at(
            "\"name\": \"pelvis\",",
            "\"name\": \"pelvis\", \"extra\": 1,"
        ),
        "skeleton[0].extra"
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_track_for_a_joint_that_is_not_in_the_skeleton_is_rejected() {
    assert_eq!(
        after(|c| c.joints[0].joint = "nobody".to_owned()),
        ["joints[0].joint"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_track_for_the_root_is_rejected() {
    assert_eq!(
        after(|c| c.joints[0].joint = "pelvis".to_owned()),
        ["joints[0].joint"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn two_tracks_for_one_joint_are_rejected_at_the_later_one() {
    assert_eq!(
        after(|c| c.joints[1].joint = "chest".to_owned()),
        ["joints[1].joint"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn two_roots_are_rejected_at_the_second() {
    assert_eq!(
        after(|c| c.skeleton[1].parent = None),
        ["skeleton[1].parent"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_skeleton_without_a_root_is_rejected() {
    assert_eq!(
        after(|c| {
            c.skeleton.clear();
            c.joints.clear();
        }),
        ["skeleton"]
    );
    // Every bone has a parent: the first one can only name a bone listed after it.
    assert_eq!(
        after(|c| {
            c.skeleton.truncate(2);
            c.joints.truncate(1);
            c.skeleton[0].parent = Some("chest".to_owned());
        }),
        ["skeleton[0].parent"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_bone_listed_before_its_parent_is_rejected() {
    assert_eq!(after(|c| c.skeleton.swap(0, 1)), ["skeleton[0].parent"]);
    // A bone is not its own parent either.
    assert_eq!(
        after(|c| c.skeleton[1].parent = Some("chest".to_owned())),
        ["skeleton[1].parent"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn an_unknown_parent_is_rejected() {
    assert_eq!(
        after(|c| c.skeleton[2].parent = Some("nobody".to_owned())),
        ["skeleton[2].parent"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_track_shorter_than_the_roots_is_rejected() {
    assert_eq!(
        after(|c| {
            c.joints[1].rotations.pop();
        }),
        ["joints[1].rotations"]
    );
    assert_eq!(
        after(|c| c.joints[2].rotations.push([0.0, 0.0, 0.0, 1.0])),
        ["joints[2].rotations"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn positions_and_rotations_of_different_length_are_rejected_once() {
    assert_eq!(
        after(|c| {
            c.root.rotations.pop();
        }),
        ["root.rotations"]
    );
    // The tracks are not blamed for a root that disagrees with itself.
    assert_eq!(
        after(|c| {
            c.root.positions.pop();
        }),
        ["root.rotations"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_clip_of_one_frame_is_rejected() {
    assert_eq!(
        after(|c| {
            c.root.positions.truncate(1);
            c.root.rotations.truncate(1);
            for track in &mut c.joints {
                track.rotations.truncate(1);
            }
        }),
        ["root.positions"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_rotation_that_is_not_of_length_one_is_rejected() {
    assert_eq!(
        after(|c| c.joints[1].rotations[1] = [0.0; 4]),
        ["joints[1].rotations[1]"]
    );
    assert_eq!(
        after(|c| c.joints[1].rotations[1] = [0.0, 0.0, 0.0, 1.01]),
        ["joints[1].rotations[1]"]
    );
    assert_eq!(
        after(|c| c.root.rotations[1] = [0.0; 4]),
        ["root.rotations[1]"]
    );
    assert_eq!(
        after(|c| c.root.rotations[2] = [0.0, 0.0, 0.0, 1.01]),
        ["root.rotations[2]"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn an_empty_title_url_licence_or_name_is_rejected() {
    assert_eq!(
        after(|c| {
            c.source.title.clear();
            c.source.url.clear();
            c.source.licence.clear();
        }),
        ["source.title", "source.url", "source.licence"]
    );
    assert_eq!(after(|c| c.name.clear()), ["name"]);
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_rate_that_is_not_positive_and_finite_is_rejected() {
    for bad in [0.0, -30.0, f32::NAN, f32::INFINITY] {
        assert_eq!(after(|c| c.rate = bad), ["rate"], "{bad}");
    }
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_number_that_is_not_finite_is_rejected_where_it_stands() {
    assert_eq!(
        after(|c| c.root.positions[1][0] = f32::NAN),
        ["root.positions[1]"]
    );
    assert_eq!(
        after(|c| c.root.positions[3][1] = f32::INFINITY),
        ["root.positions[3]"]
    );
    assert_eq!(
        after(|c| c.joints[0].rotations[1][0] = f32::NAN),
        ["joints[0].rotations[1]"]
    );
    assert_eq!(
        after(|c| c.joints[0].rotations[3][0] = f32::NAN),
        ["joints[0].rotations[3]"]
    );
    assert_eq!(
        after(|c| c.skeleton[1].offset[2] = f32::NAN),
        ["skeleton[1].offset"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn nan_in_the_text_is_a_parse_error() {
    let text = change(&step(), "\"rate\": 30.0", "\"rate\": NaN");
    assert!(matches!(
        clip::load(&text),
        Err(motion_formats::FormatError::Parse { .. })
    ));
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_source_file_that_is_not_a_plain_relative_path_is_rejected() {
    for bad in ["../x", "/x", "C:/x", "a\\b", ""] {
        assert_eq!(
            after(|c| c.source.file = Some(bad.to_owned())),
            ["source.file"],
            "{bad}"
        );
    }
    assert_eq!(after(|c| c.source.file = None), none());
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_body_name_that_is_empty_is_rejected() {
    assert_eq!(after(|c| c.body = Some(String::new())), ["body"]);
    assert_eq!(after(|c| c.body = None), none());
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_closing_joint_rotation_off_by_a_hundredth_of_a_radian_is_rejected() {
    assert_eq!(
        after(|c| c.joints[1].rotations[3] = mul(c.joints[1].rotations[0], about_x(0.01))),
        ["joints[1].rotations[3]"]
    );
    // The same size of error is fine inside the cycle and when the clip does not close.
    assert_eq!(
        after(|c| c.joints[1].rotations[2] = mul(c.joints[1].rotations[0], about_x(0.01))),
        none()
    );
    assert_eq!(
        after(|c| {
            c.cyclic = false;
            c.joints[1].rotations[3] = mul(c.joints[1].rotations[0], about_x(0.01));
        }),
        none()
    );
    assert_eq!(
        after(|c| c.joints[1].rotations[3] = mul(c.joints[1].rotations[0], about_x(0.0005))),
        none()
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_closing_height_off_by_two_millimetres_is_rejected() {
    assert_eq!(
        after(|c| c.root.positions[3][1] += 0.002),
        ["root.positions[3]"]
    );
    assert_eq!(
        after(|c| c.root.positions[3][1] -= 0.002),
        ["root.positions[3]"]
    );
    assert_eq!(after(|c| c.root.positions[3][1] += 0.0005), none());
    assert_eq!(
        after(|c| {
            c.cyclic = false;
            c.root.positions[3][1] += 0.002;
        }),
        none()
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_closing_tilt_off_by_a_hundredth_of_a_radian_is_rejected() {
    assert_eq!(
        after(|c| c.root.rotations[3] = mul(about_x(0.01), c.root.rotations[3])),
        ["root.rotations[3]"]
    );
    assert_eq!(
        after(|c| c.root.rotations[3] = mul(about_x(-0.01), c.root.rotations[3])),
        ["root.rotations[3]"]
    );
    assert_eq!(
        after(|c| c.root.rotations[3] = mul(about_x(0.0005), c.root.rotations[3])),
        none()
    );
    assert_eq!(
        after(|c| {
            c.cyclic = false;
            c.root.rotations[3] = mul(about_x(0.01), c.root.rotations[3]);
        }),
        none()
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_closing_frame_turned_and_moved_on_is_accepted() {
    // The example turns by 0.2 rad and moves 0.5 m; a second turn and move is as good.
    assert_eq!(
        after(|c| {
            c.root.rotations[3] = mul(about_y(1.0), c.root.rotations[3]);
            c.root.positions[3][0] += 3.0;
            c.root.positions[3][2] -= 2.0;
        }),
        none()
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_closing_rotation_written_as_its_negative_is_accepted() {
    let negate = |q: [f32; 4]| q.map(|p| -p);
    assert_eq!(
        after(|c| c.joints[1].rotations[3] = negate(c.joints[1].rotations[3])),
        none()
    );
    assert_eq!(
        after(|c| c.root.rotations[3] = negate(c.root.rotations[3])),
        none()
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn the_faults_of_a_closing_frame_are_accepted_when_the_clip_is_not_cyclic() {
    assert_eq!(
        after(|c| {
            c.cyclic = false;
            c.joints[0].rotations[3] = mul(c.joints[0].rotations[0], about_x(0.3));
            c.root.positions[3][1] += 0.1;
            c.root.rotations[3] = mul(about_x(0.3), c.root.rotations[3]);
        }),
        none()
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_duplicate_or_empty_bone_name_is_rejected_at_the_later_bone() {
    assert_eq!(
        after(|c| c.skeleton[2].name = "chest".to_owned()),
        ["skeleton[2].name"]
    );
    assert_eq!(after(|c| c.skeleton[2].name.clear()), ["skeleton[2].name"]);
}

// AC: MP-01.2, MP-01.8
#[test]
fn an_empty_joint_name_in_a_track_is_rejected_with_its_message() {
    let mut clip = step_clip();
    clip.joints[0].joint.clear();
    match clip::validate(&clip) {
        Err(motion_formats::FormatError::Invalid(found)) => {
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].path, "joints[0].joint");
            assert_eq!(found[0].message, "must not be empty");
        }
        other => panic!("unexpected {other:?}"),
    }
}
