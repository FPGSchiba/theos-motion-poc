//! The committed files of the phase: the real body `bodies/human.body.ron` with the synthetic walk
//! and punch, and the clip list. The other tests use the stand-in, whose sizes nobody tunes; here
//! the two bodies are compared, so that what holds for one holds for the other.

use motion_formats::body::{self, Axis, Body, Role};
use motion_import::licence::allowed;
use motion_import::list::ClipList;
use motion_import::play::play;
use motion_import::shape::Play;

use crate::rig::standin;
use crate::synth::{WALK_CUT, punch_text_of, run_on, walk_text_of};

const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");
const LIST: &str = include_str!("../../../../clips/clips.ron");

fn human() -> Body {
    body::load(HUMAN).expect("the human body loads")
}

/// The names and roles of the parts, in their order.
fn parts(body: &Body) -> Vec<(&str, Option<&[Role]>)> {
    body.parts
        .iter()
        .map(|part| (part.name.as_str(), part.roles.as_deref()))
        .collect()
}

/// The names, ends (parent, child) and axes of the joints, in their order.
fn joints(body: &Body) -> Vec<([&str; 3], Vec<Axis>)> {
    body.joints
        .iter()
        .map(|joint| {
            (
                [&joint.name, &joint.parent, &joint.child].map(String::as_str),
                joint.axes.iter().map(|axis| axis.axis).collect(),
            )
        })
        .collect()
}

// AC: MP-03.5
#[test]
fn the_human_has_the_parts_joints_and_axes_of_the_stand_in() {
    let (human, standin) = (human(), standin());
    assert_eq!(parts(&human), parts(&standin));
    assert_eq!(joints(&human), joints(&standin));
}

// AC: MP-03.5
#[test]
fn a_synthetic_walk_plays_on_the_human() {
    let body = human();
    let clip = run_on(&body, &walk_text_of(&body), WALK_CUT, &Play::Cycle);
    assert!(clip.cyclic);
    assert_eq!(clip.body.as_deref(), Some("human"));
    let report = play(&clip, &body).expect("plays");
    // 29 intervals at 30 frames/s, three times, at 60 steps/s: 174 steps and the first.
    assert_eq!(report.steps, 175);
    assert_eq!(report.beyond_limits, []);
    // The feet stay near the ground: the source's leg is as long as the body's.
    assert!(
        report.foot_low > -0.1 && report.foot_high < 0.1,
        "{} to {}",
        report.foot_low,
        report.foot_high
    );
}

// AC: MP-03.5
#[test]
fn a_synthetic_punch_plays_on_the_human() {
    let body = human();
    let clip = run_on(
        &body,
        &punch_text_of(&body),
        (None, None),
        &Play::Once { heading: 0.0 },
    );
    assert!(!clip.cyclic);
    let report = play(&clip, &body).expect("plays");
    assert_eq!(report.steps, 59);
    let speeds: Vec<(&str, bool)> = report
        .strikers
        .iter()
        .map(|striker| (striker.part.as_str(), striker.speed > 1.0))
        .collect();
    assert_eq!(speeds, [("left_hand", false), ("right_hand", true)]);
}

// AC: MP-03.4
#[test]
fn the_committed_list_names_a_walk_and_a_punch_that_may_be_used() {
    let list = ClipList::load(LIST).expect("the committed list loads");
    let names: Vec<&str> = list.clips.iter().map(|clip| clip.name.as_str()).collect();
    assert_eq!(names, ["walk", "cross_right"]);
    for clip in &list.clips {
        assert_eq!(allowed(clip), Ok("CC-BY-3.0"), "{}", clip.name);
    }
    assert_eq!(list.clips[0].play, Play::Cycle);
    assert!(matches!(list.clips[1].play, Play::Once { .. }));
}
