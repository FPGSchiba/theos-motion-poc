//! The punches of a sweep: one scene run from many starts of its last clip, and the peak of that clip
//! alone. Every clip and scene is synthetic.

use std::sync::LazyLock;

use glam::{DQuat, DVec3};
use motion_drive::sweep::Outcome;
use motion_formats::body::Body;
use motion_formats::scene::{Scene, SceneClip};
use motion_formats::strike::{self, Attempt};

use crate::stages::cut;
use crate::sweeps::{Files, of_scene, plan, punching, value, walking, without_help};
use crate::synthetic::{human, punch};

/// A grid scene that costs next to nothing: these tests are about the punches.
fn short() -> Scene {
    walking("short", 1, 2)
}

fn run(scene: Scene, starts: (u32, u32), lifts: &[f64]) -> Outcome {
    let files = Files::holding(&[short(), scene]);
    let sweep = files.prepare(plan(&["short"], &[], starts.0, starts.1, lifts));
    sweep.expect("a sweep").run(None).expect("an outcome")
}

static HUNDRED: LazyLock<Outcome> = LazyLock::new(|| run(punching(), (60, 100), &[500.0]));

// AC: MP-08.5
#[test]
fn a_hundred_starts_over_a_walk_give_a_hundred_reports() {
    let reports = &HUNDRED.reports;
    assert_eq!(reports.len(), 100);
    for ((name, report), start) in reports.iter().zip(60_u32..) {
        strike::validate(report).expect("a valid report");
        assert_eq!(*name, format!("punch-{start:03}.strikes.json"));
        assert_eq!(report.episode, format!("punch-{start:03}.episode.msgpack"));
        // The punch lasts 72 steps; its blends are the first and the last 15.
        let attempt = Attempt {
            part: "right_hand".to_owned(),
            first_step: start + 14,
            last_step: start + 56,
        };
        assert_eq!(report.attempts, Some(vec![attempt]), "{name}");
    }
    assert_eq!(reports[99].0, "punch-159.strikes.json");
    let hits = reports.iter().filter(|(_, r)| r.strikes.len() == 1).count();
    assert!(hits >= 95, "{hits} strikes");

    let values = of_scene(&HUNDRED, "punch-starts");
    assert_eq!(value(&values, "episodes"), Some(100.0));
    assert_eq!(value(&values, "attempts"), Some(100.0));
    let missed = u32::try_from(100 - hits).expect("a small count");
    assert_eq!(value(&values, "missed_attempts"), Some(f64::from(missed)));
}

#[test]
fn a_run_ends_with_its_punch() {
    // From step 60 to 60 + 72 = 132, that is 2.2 s, and so on for the later starts.
    let steps: u32 = (60..160).map(|start| start + 72).sum();
    let values = of_scene(&HUNDRED, "punch-starts");
    assert_eq!(value(&values, "falls"), Some(0.0), "all runs are whole");
    let seconds = value(&values, "measured_time").expect("a time");
    assert!(
        (seconds - f64::from(steps) / 60.0).abs() < 1e-6,
        "{seconds}"
    );
}

/// The punch scene with its punch played from `from` s on.
fn punching_from(from: f32) -> Scene {
    let mut scene = punching();
    scene.clips.as_mut().expect("clips")[1].from = Some(from);
    scene
}

#[test]
fn the_attempt_lies_between_the_blends() {
    // Start 60 is 1.0 s, so the punch has its full weight from 1.25 s to 1.95 s. Step 74 ends at
    // 75/60 = 1.25 s and step 116 at 117/60 = 1.95 s.
    let attempts = HUNDRED.reports[0].1.attempts.as_ref().expect("attempts");
    assert_eq!((attempts[0].first_step, attempts[0].last_step), (74, 116));

    // From 0.25 s on the clip plays for 0.95 s: full from 1.25 s to 1.7 s, which step 101 ends at.
    // From 0.3 s on it is 0.9 s and 1.65 s; the `f32` nearest to 0.3 is a little more, which must
    // not cost the last step.
    for (from, last, steps) in [(0.25, 101, 117.0), (0.3, 98, 114.0)] {
        let outcome = run(punching_from(from), (60, 1), &[500.0]);
        let attempts = outcome.reports[0].1.attempts.as_ref().expect("attempts");
        let got = (attempts[0].first_step, attempts[0].last_step);
        assert_eq!(got, (74, last), "from {from}");
        let values = of_scene(&outcome, "punch-starts");
        let seconds = value(&values, "measured_time").expect("a time");
        assert!(
            (seconds - steps / 60.0).abs() < 1e-9,
            "from {from}: {seconds}"
        );
    }
}

#[test]
fn the_last_clip_is_the_one_that_moves() {
    let mut scene = punching();
    let clips = scene.clips.as_mut().expect("clips");
    let first = SceneClip {
        start_step: 10,
        ..clips[1].clone()
    };
    clips.insert(1, first);
    let outcome = run(scene, (60, 2), &[500.0]);
    let steps = |n: usize| {
        let attempt = &outcome.reports[n].1.attempts.as_ref().expect("attempts")[0];
        (attempt.first_step, attempt.last_step)
    };
    assert_eq!([steps(0), steps(1)], [(74, 116), (75, 117)]);
}

/// `3x² - 2x³` between 0 and 1, as the formula of the synthetic punch.
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Where the centre of the right hand is from the pelvis at `t` s of the synthetic punch, worked out
/// from the formulas of `synthetic::punch` and the rest pose of the body alone.
fn hand(body: &Body, t: f64) -> DVec3 {
    let point = |p: [f32; 3]| DVec3::from_array(p.map(f64::from));
    let part = |name: &str| point(body.parts[body.part_index(name).expect("a part")].position);
    let anchor = |name: &str| point(body.parent_joint(name).expect("a joint").anchor);
    let turn = smooth((t - 0.2) / 0.6);
    let reach = smooth((t - 0.48) / 0.24);
    let chain = [
        (part("pelvis"), -0.6 * turn),
        (anchor("chest"), 0.9 * turn),
        (anchor("right_upper_arm"), 1.5 - 0.3 * reach),
        (anchor("right_forearm"), 2.3 * (1.0 - reach)),
        (anchor("right_hand"), 0.0),
    ];
    let next = chain[1..].iter().map(|(at, _)| *at);
    let ends = next.chain(std::iter::once(part("right_hand")));
    let mut angle = 0.0;
    chain
        .iter()
        .zip(ends)
        .map(|((from, turned), to)| {
            angle += turned;
            DQuat::from_rotation_y(angle) * (to - *from)
        })
        .sum()
}

/// The speed of the hand from the pelvis at `t` s of the synthetic punch, in m/s.
fn hand_speed(body: &Body, t: f64) -> f64 {
    (hand(body, t + 1e-4) - hand(body, t - 1e-4)).length() / 2e-4
}

#[test]
fn the_peak_of_the_clip_alone_is_never_in_a_blend() {
    let body = human();
    // The hand is fastest at 0.6 s of the clip. From 0.40625 s on that is in the first blend, and in
    // the clip cut at 0.75 s it is in the last one.
    let cases = [
        (0.40625, punch(&body), 14..=31),
        (0.0, cut(&punch(&body), 46), 14..=29),
    ];
    for (from, clip, attempt) in cases {
        let files = Files::holding(&[short(), punching_from(from)]);
        files.write_punch(&clip);
        let sweep = files.prepare(plan(&["short"], &[], 60, 1, &[500.0]));
        let outcome = sweep.expect("a sweep").run(None).expect("an outcome");
        let given = &outcome.reports[0].1.attempts.as_ref().expect("attempts")[0];
        assert_eq!(given.first_step - 60..=given.last_step - 60, attempt);
        let speed = |step: u32| hand_speed(&body, f64::from(from) + f64::from(step + 1) / 60.0);
        let expected = attempt.map(speed).fold(0.0, f64::max);
        assert!(expected < 0.9 * hand_speed(&body, 0.6), "{expected}");
        let values = of_scene(&outcome, "punch-starts");
        let peak = value(&values, "clip_peak_limb_speed").expect("the clip's peak");
        assert!(
            (peak / expected - 1.0).abs() < 0.03,
            "{peak}, not {expected}"
        );
    }
}

#[test]
fn the_peak_of_the_clip_alone_is_the_speed_of_its_hand() {
    let body = human();
    let speed = |step: u32| hand_speed(&body, f64::from(step + 1) / 60.0);
    let expected = (14..=56).map(speed).fold(0.0, f64::max);
    assert!((5.0..9.0).contains(&expected), "{expected} m/s");
    let values = of_scene(&HUNDRED, "punch-starts");
    let clip = value(&values, "clip_peak_limb_speed").expect("the clip's peak");
    assert!(
        (clip / expected - 1.0).abs() < 0.02,
        "{clip}, not {expected}"
    );

    let doll = value(&values, "peak_limb_speed").expect("the doll's peak");
    let share = value(&values, "peak_limb_speed_share").expect("the share");
    assert!((share - 100.0 * doll / clip).abs() < 1e-9, "{share} %");

    // Neither the helper nor what else happens in the scene changes the clip.
    let mut scene = punching();
    scene.start.yaw = 0.7;
    let other = run(scene, (60, 1), &[700.0]);
    let again = value(&of_scene(&other, "punch-starts"), "clip_peak_limb_speed").expect("a peak");
    assert!((again - clip).abs() < 1e-3, "{again}, not {clip}");
}

#[test]
fn a_doll_that_falls_before_its_attempt_misses() {
    let files = Files::holding(&[short(), punching()]);
    let plan = without_help(plan(&["short"], &[], 158, 1, &[0.0]));
    let outcome = files.prepare(plan).expect("a sweep").run(None);
    let outcome = outcome.expect("an outcome");
    let (name, report) = &outcome.reports[0];
    assert_eq!(name, "punch-158.strikes.json");
    strike::validate(report).expect("a valid report");
    assert_eq!(report.attempts.as_ref().map(Vec::len), Some(1));
    assert_eq!(report.strikes.len(), 0);
    let values = of_scene(&outcome, "punch-starts");
    assert_eq!(value(&values, "falls"), Some(1.0));
    assert_eq!(value(&values, "missed_attempts"), Some(1.0));
    assert_eq!(value(&values, "peak_limb_speed_share"), None);
}

#[test]
fn a_broken_run_has_no_report_and_misses() {
    // Two shoves that add up to an infinite force, as in `episode.rs`.
    let mut scene = crate::sweeps::shoved(punching(), 20, 1);
    let shoves = scene.shoves.as_mut().expect("a shove");
    shoves[0].force = [3e38, 0.0, 0.0];
    let twice = shoves[0].clone();
    shoves.push(twice);
    let outcome = run(scene, (60, 2), &[500.0]);
    assert_eq!(outcome.reports.len(), 0);
    let values = of_scene(&outcome, "punch-starts");
    assert_eq!(value(&values, "broken_episodes"), Some(2.0));
    assert_eq!(value(&values, "attempts"), Some(2.0));
    assert_eq!(value(&values, "missed_attempts"), Some(2.0));
}
