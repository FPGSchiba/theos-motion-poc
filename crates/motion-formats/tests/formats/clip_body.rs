//! A clip checked against its body (`clip::check_with_body`, §6.2): the example fits the example
//! doll, and each rule of a retargeted clip names its path.

use motion_formats::body;
use motion_formats::clip::{self, Bone, Clip};

use crate::clip::step_clip;
use crate::support::{example, paths};

/// The paths of the problems of the example clip, changed by `edit`, against the example doll.
fn after(edit: impl FnOnce(&mut Clip)) -> Vec<String> {
    let doll = body::load(&example("doll.body.ron")).expect("the doll loads");
    let mut clip = step_clip();
    edit(&mut clip);
    paths(clip::check_with_body(&clip, &doll))
}

fn none() -> Vec<String> {
    Vec::new()
}

// AC: MP-01.2, MP-01.8
#[test]
fn the_example_fits_the_example_doll() {
    assert_eq!(after(|_| {}), none());
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_clip_without_the_body_or_with_another_one_is_rejected() {
    assert_eq!(after(|c| c.body = None), ["body"]);
    assert_eq!(after(|c| c.body = Some("giant".to_owned())), ["body"]);
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_bone_that_is_no_part_is_rejected() {
    assert_eq!(
        after(|c| c.skeleton.push(Bone {
            name: "tail".to_owned(),
            parent: Some("hand".to_owned()),
            offset: [0.0, 0.0, 0.0],
        })),
        ["skeleton[5].name"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_part_missing_from_the_skeleton_is_rejected() {
    assert_eq!(
        after(|c| {
            c.skeleton.pop();
            c.joints.pop();
        }),
        ["skeleton"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_root_that_is_not_the_pelvis_is_rejected() {
    assert_eq!(
        after(|c| {
            c.skeleton[0].parent = Some("chest".to_owned());
            c.skeleton[1].parent = None;
        }),
        ["skeleton[1].name"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_wrong_parent_is_rejected() {
    assert_eq!(
        after(|c| c.skeleton[2].parent = Some("pelvis".to_owned())),
        ["skeleton[2].parent"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn an_offset_off_by_two_millimetres_is_rejected_and_by_half_a_millimetre_accepted() {
    assert_eq!(
        after(|c| c.skeleton[3].offset[0] += 0.002),
        ["skeleton[3].offset"]
    );
    assert_eq!(
        after(|c| c.skeleton[4].offset[1] -= 0.002),
        ["skeleton[4].offset"]
    );
    assert_eq!(after(|c| c.skeleton[3].offset[0] += 0.0005), none());
}

// AC: MP-01.2, MP-01.8
#[test]
fn the_offset_of_the_pelvis_is_its_centre() {
    assert_eq!(
        after(|c| c.skeleton[0].offset[1] += 0.002),
        ["skeleton[0].offset"]
    );
    // Longer legs: a pelvis carried higher is a clip for another body.
    assert_eq!(
        after(|c| c.skeleton[0].offset[1] = 0.2),
        ["skeleton[0].offset"]
    );
}

// AC: MP-01.2, MP-01.8
#[test]
fn a_wrong_parent_does_not_also_blame_the_offset() {
    assert_eq!(
        after(|c| {
            c.skeleton[4].parent = Some("chest".to_owned());
        }),
        ["skeleton[4].parent"]
    );
}
