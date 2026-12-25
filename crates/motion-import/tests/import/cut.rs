//! Cutting a part out of a raw clip.

use motion_formats::clip::{Clip, validate};
use motion_import::shape::{ShapeError, cut};

use crate::rig::{Rig, Target, standin};

fn raw(frames: usize) -> Clip {
    let body = standin();
    Rig::new(body.clone()).clip(&Target::moving(&body, frames))
}

fn track<'a>(clip: &'a Clip, part: &str) -> &'a [[f32; 4]] {
    &clip
        .joints
        .iter()
        .find(|t| t.joint == part)
        .expect("a track")
        .rotations
}

// AC: MP-03.5
#[test]
fn cutting_nothing_gives_the_whole_clip() {
    let clip = raw(10);
    assert_eq!(cut(&clip, None, None).expect("cuts"), clip);
}

// AC: MP-03.5
#[test]
fn a_cut_keeps_both_ends_of_the_range() {
    let clip = raw(10);
    let part = cut(&clip, Some(2), Some(5)).expect("cuts");
    assert_eq!(part.frames(), 4);
    assert_eq!(part.root.positions, clip.root.positions[2..=5]);
    assert_eq!(part.root.rotations, clip.root.rotations[2..=5]);
    for t in &clip.joints {
        assert_eq!(track(&part, &t.joint), &t.rotations[2..=5], "{}", t.joint);
    }
    assert_eq!(
        (&part.name, part.rate, &part.skeleton),
        (&clip.name, clip.rate, &clip.skeleton)
    );
    let tail = cut(&clip, Some(7), None).expect("cuts");
    assert_eq!(tail.root.positions, clip.root.positions[7..]);
    let head = cut(&clip, None, Some(3)).expect("cuts");
    assert_eq!(head.root.positions, clip.root.positions[..=3]);
}

// AC: MP-03.5
#[test]
fn a_cut_is_never_cyclic() {
    let body = standin();
    let mut clip = Rig::new(body.clone()).clip(&Target::at_rest(&body, 5));
    clip.cyclic = true;
    validate(&clip).expect("a clip that stands still closes");
    let part = cut(&clip, Some(1), Some(3)).expect("cuts");
    assert!(!part.cyclic);
    assert_eq!(part.frames(), 3);
}

// AC: MP-03.5
#[test]
fn ranges_that_are_no_clip_are_refused() {
    let clip = raw(10);
    for (first, last) in [
        (Some(0), Some(10)),
        (Some(5), Some(3)),
        (Some(4), Some(4)),
        (Some(12), None),
        (None, Some(0)),
    ] {
        let error = cut(&clip, first, last).expect_err("refused");
        assert!(
            matches!(error, ShapeError::Range { frames: 10, .. }),
            "{first:?} {last:?}: {error}"
        );
    }
}

// AC: MP-03.5
#[test]
fn a_clip_that_is_not_valid_is_refused_by_cut() {
    let mut clip = raw(10);
    clip.rate = 0.0;
    assert!(matches!(cut(&clip, None, None), Err(ShapeError::Format(_))));
}
