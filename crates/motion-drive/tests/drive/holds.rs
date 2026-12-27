//! A later clip that is held at a time of its own until a step. Every clip is synthetic.

use motion_clips::rotation::{about_y, log, vec3};
use motion_clips::{JointState, Pose};
use motion_drive::{DriveError, Track};
use motion_formats::body::Body;
use motion_formats::clip::Clip;
use motion_formats::scene::Hold;

use crate::layers::{apart, turn_of, world_of};
use crate::stages::{
    PUNCH_AT, Played, STEP, joint, played, punch_over_walk, sampler, stage_of, time, track_of,
};
use crate::sweeps::{Files, punching, scenes, small};
use crate::synthetic::{human, punch, walk};

/// The joints that take the rotation of the later clip as it is, by their child part.
const FREE: [&str; 6] = [
    "left_upper_arm",
    "left_forearm",
    "left_hand",
    "right_upper_arm",
    "right_forearm",
    "right_hand",
];

/// Where the punch is held unless a test says otherwise, in s: the right arm is moving fast there.
const AT: f32 = 0.55;

/// `clip` from `PUNCH_AT` on, starting at `from` and held at `at` until `until_step`.
fn held(clip: &Clip, from: Option<f32>, at: f32, until_step: u32) -> Played {
    Played {
        from,
        hold: Some(Hold { at, until_step }),
        ..played(clip, PUNCH_AT)
    }
}

/// The track of `later` over the synthetic walk.
fn over_walk(body: &Body, later: Played) -> Track {
    track_of(&stage_of(body, 0.0, &[played(&walk(body), 0), later]))
}

/// The punch over the walk from 2.0 s on, held from 2.55 s to 3.0 s; it ends at 3.65 s.
fn held_punch(body: &Body) -> Track {
    over_walk(body, held(&punch(body), None, AT, 180))
}

/// The state of the joint above `part`.
fn state(body: &Body, pose: &Pose, part: &str) -> JointState {
    pose.joints[joint(body, part)]
}

/// The pose of the punch alone at `seconds`.
fn alone(body: &Body, seconds: f64) -> Pose {
    sampler(body, &punch(body)).sample(seconds).expect("a pose")
}

/// Asserts that the free joints of `track` stand still at `seconds` as in the punch at `at`.
fn assert_held(body: &Body, track: &Track, seconds: f64, at: f32) {
    let pose = track.pose(seconds).expect("a pose");
    let own = alone(body, f64::from(at));
    for part in FREE {
        let [got, want] = [&pose, &own].map(|p| state(body, p, part));
        // Equal in bits, but for the 1e-17 that the blend leaves where the clip has a 0.
        let mut parts = got.rotation.iter().zip(want.rotation);
        let equal = parts.all(|(a, b)| (a - b).abs() < 1e-12);
        assert!(equal, "{part}, {seconds} s: {got:?} and {want:?}");
        let still = got.angular_velocity.iter().all(|v| v.abs() < 1e-9);
        assert!(still, "{part}, {seconds} s: {got:?}");
    }
}

#[test]
fn before_the_hold_the_clip_plays_as_without_it() {
    let body = human();
    let [track, plain] = [held_punch(&body), punch_over_walk(&body, 0.0)];
    for step in 0..=151 {
        let t = time(step);
        assert!(t < 2.549);
        assert_eq!(track.pose(t), plain.pose(t), "step {step}");
    }
}

#[test]
fn in_the_hold_the_free_joints_stand_still() {
    let body = human();
    let track = held_punch(&body);
    for t in [2.552, 2.75, 2.998] {
        assert_held(&body, &track, t, AT);
    }
}

#[test]
fn after_the_hold_the_clip_plays_on_from_where_it_stood() {
    let body = human();
    let [track, plain] = [held_punch(&body), punch_over_walk(&body, 0.0)];
    let at = f64::from(AT);
    for s in [0.002, 0.05, 0.1, 0.2, 0.39] {
        let pose = track.pose(3.0 + s).expect("a pose");
        // The same clip without the hold is there `s` after 2.55 s, also at its full weight.
        let same = plain.pose(2.0 + at + s).expect("a pose");
        let own = alone(&body, at + s);
        for part in FREE {
            let error = apart(turn_of(&body, &pose, part), turn_of(&body, &own, part));
            assert!(error < 1e-6, "{part}, {s} s: {error} rad off");
            let [got, want] = [&pose, &same].map(|p| state(&body, p, part).angular_velocity);
            let near = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5);
            assert!(near, "{part}, {s} s: {got:?} and {want:?}");
        }
    }
    let pose = track.pose(3.05).expect("a pose");
    let speed = state(&body, &pose, "right_forearm").angular_velocity[1].abs();
    assert!(speed > 5.0, "the elbow opens again: {speed} rad/s");
}

#[test]
fn at_the_end_of_the_hold_the_velocity_is_the_central_difference_of_the_track() {
    let body = human();
    let track = held_punch(&body);
    // 1 ms either side of 3.0 s: the clip stands before, and plays on after.
    let [before, after] = [2.999, 3.001].map(|t| track.pose(t).expect("a pose"));
    let pose = track.pose(3.0).expect("a pose");
    let mut moving = 0.0_f64;
    for part in FREE {
        let [first, last] = [&before, &after].map(|p| turn_of(&body, p, part));
        // The velocity is in the frame of the joint, as the rotation difference from the first.
        let want = log(first.inverse() * last) / 0.002;
        let got = vec3(state(&body, &pose, part).angular_velocity);
        let error = (got - want).length();
        assert!(
            error < 1e-3 * (1.0 + want.length()),
            "{part}: {got} and {want}"
        );
        moving = moving.max(got.length());
    }
    assert!(moving > 1.0, "the free joints move at most {moving} rad/s");
}

#[test]
fn the_times_of_a_layer_include_its_hold() {
    let body = human();
    let times = held_punch(&body).layer_times()[0];
    let got = [times.start, times.full_from, times.full_to, times.end];
    for (got, want) in got.iter().zip([2.0, 2.25, 3.4, 3.65]) {
        assert!((got - want).abs() < 1e-6, "{times:?}");
    }
    // Once the clip has ended, the walk is alone again.
    let walking = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    let [track, before] = [held_punch(&body), punch_over_walk(&body, 0.0)];
    assert_ne!(track.pose(3.5), walking.pose(3.5));
    assert_eq!(before.pose(3.5), walking.pose(3.5));
    assert_eq!(track.pose(3.66), walking.pose(3.66));
}

#[test]
fn a_clip_held_from_its_first_step_blends_in_while_it_stands() {
    let body = human();
    let from = 0.3_f32;
    let track = over_walk(&body, held(&punch(&body), Some(from), from, 150));
    for t in [2.26, 2.4, 2.498] {
        assert_held(&body, &track, t, from);
    }
    let walking = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    let over = alone(&body, f64::from(from));
    // Half and a quarter of the blend, where 3w² - 2w³ is 0.5 and 0.15625.
    for (into, weight) in [(0.0625, 0.156_25), (0.125, 0.5)] {
        let [got, under] = [&track, &walking].map(|t| t.pose(2.0 + into).expect("a pose"));
        for part in ["left_upper_arm", "right_upper_arm", "right_forearm"] {
            let [got, under, over] = [&got, &under, &over].map(|p| turn_of(&body, p, part));
            assert!(apart(under, over) > 0.1, "{part}: the clips differ");
            let error = apart(got, under.slerp(over, weight));
            assert!(error < 1e-6, "{part}, {into} s: {error} rad off");
        }
    }
}

#[test]
fn a_hold_may_last_past_the_end_of_the_scene() {
    let body = human();
    let clips = [
        played(&walk(&body), 0),
        held(&punch(&body), None, AT, u32::MAX),
    ];
    let mut stage = stage_of(&body, 0.0, &clips);
    stage.scene.steps = 200;
    let track = track_of(&stage);
    for step in [160, 199] {
        assert_held(&body, &track, time(step), AT);
    }
}

#[test]
fn a_hold_of_no_length_changes_nothing() {
    let body = human();
    let clip = punch(&body);
    // Held at its start until its start, and until 2.5 s at a time the clip reaches at 2.55 s.
    for (from, at, until_step) in [(Some(0.3), 0.3, PUNCH_AT), (None, AT, 150)] {
        let mut without = played(&clip, PUNCH_AT);
        without.from = from;
        let plain = over_walk(&body, without);
        let track = over_walk(&body, held(&clip, from, at, until_step));
        assert_eq!(track.layer_times(), plain.layer_times());
        for step in 110..200 {
            let t = time(step);
            assert_eq!(track.pose(t), plain.pose(t), "held at {at} s, step {step}");
        }
    }
}

/// Why a track with `later` over the walk is refused; `None` when it is not.
fn refusal(body: &Body, mut later: Played) -> Option<DriveError> {
    later.file = "clips/later.clip.json".to_owned();
    let stage = stage_of(body, 0.0, &[played(&walk(body), 0), later]);
    Track::new(&stage, STEP).err()
}

#[test]
fn the_hold_counts_in_the_shortest_time_of_a_clip() {
    let body = human();
    let clip = punch(&body);
    // 0.4 s of the clip are left; the hold adds 0.2 s, or a step, which is too little.
    let mut without = played(&clip, PUNCH_AT);
    without.from = Some(0.8);
    let short = [without, held(&clip, Some(0.8), 0.8, PUNCH_AT + 1)];
    for later in short {
        let error = refusal(&body, later);
        assert!(
            matches!(error, Some(DriveError::LayerShort { .. })),
            "{error:?}"
        );
    }
    let error = refusal(&body, held(&clip, Some(0.8), 0.8, PUNCH_AT + 12));
    assert!(error.is_none(), "{error:?}");
}

#[test]
fn a_hold_past_the_end_of_the_clip_is_refused() {
    let body = human();
    let clip = punch(&body);
    // Also where the clip starts past its end, and where it would not be held at all.
    for (from, until_step) in [(None, 300), (Some(1.25), 300), (None, PUNCH_AT)] {
        let error = refusal(&body, held(&clip, from, 1.3, until_step)).expect("a refusal");
        assert!(
            matches!(&error, DriveError::HoldPastEnd { file, at, duration }
                if file == "clips/later.clip.json"
                    && (at - 1.3).abs() < 1e-6
                    && (duration - 1.2).abs() < 1e-6),
            "{error:?}"
        );
        let message = error.to_string();
        for word in ["`clips/later.clip.json`", "1.300 s", "1.200 s"] {
            assert!(message.contains(word), "`{word}` is not in: {message}");
        }
    }
    // The last frame can be held; the `f32` of 1.2 is a little more than the end.
    let track = over_walk(&body, held(&clip, None, 1.2, 300));
    assert_held(&body, &track, 4.0, 1.2);
}

#[test]
fn a_sweep_refuses_a_punch_clip_with_a_hold() {
    let mut scene = punching();
    scene.clips.as_mut().expect("clips")[1].hold = Some(Hold {
        at: AT,
        until_step: 180,
    });
    let files = Files::holding(&scenes());
    files.write_scene("punch", &scene);
    let error = files.prepare(small()).map(drop).expect_err("a refusal");
    assert!(
        matches!(&error, DriveError::PunchHold { scene } if scene == "punch"),
        "{error:?}"
    );
    let message = error.to_string();
    assert!(
        message.contains("`punch`") && message.contains("`hold`"),
        "{message}"
    );
}

#[test]
fn a_later_clip_plays_over_a_held_one() {
    let body = human();
    let clip = punch(&body);
    let clips = [
        played(&walk(&body), 0),
        held(&clip, None, AT, 240),
        played(&clip, 150),
    ];
    let track = track_of(&stage_of(&body, 0.0, &clips));
    // The second punch plays from 2.5 s to 3.7 s, at its full weight from 2.75 s to 3.45 s.
    for t in [2.8, 3.1, 3.4] {
        let pose = track.pose(t).expect("a pose");
        let own = alone(&body, t - 2.5);
        for part in FREE {
            let error = apart(turn_of(&body, &pose, part), turn_of(&body, &own, part));
            assert!(error < 1e-6, "{part}, {t} s: {error} rad off");
        }
    }
    assert_held(&body, &track, 3.8, AT);
}

#[test]
fn the_chest_of_a_held_clip_keeps_its_aim_over_a_turning_base() {
    let body = human();
    let clip = punch(&body);
    let yaw = 0.5_f32;
    let from = 0.3_f32;
    // The base is the punch too: its pelvis turns by -0.6 rad from 0.2 s to 0.8 s.
    let later = Played {
        from: Some(from),
        hold: Some(Hold {
            at: from,
            until_step: 60,
        }),
        ..played(&clip, 0)
    };
    let track = track_of(&stage_of(&body, yaw, &[played(&clip, 0), later]));
    let own = alone(&body, f64::from(from));
    let want = about_y(f64::from(yaw)) * world_of(&body, &own, "chest");
    let poses = [0.3, 0.5, 0.7, 0.9].map(|t| track.pose(t).expect("a pose"));
    for pose in &poses {
        let error = apart(world_of(&body, pose, "chest"), want);
        assert!(error < 1e-5, "{error} rad off");
    }
    let [first, last] = [&poses[0], &poses[3]].map(|p| world_of(&body, p, "pelvis"));
    let turned = apart(first, last);
    assert!(turned > 0.5, "the pelvis turns by {turned} rad only");
}

#[test]
fn a_clip_without_a_hold_plays_as_before_there_were_holds() {
    // Printed by the code before `hold` was added: y and w of the rotation and the velocity about
    // Y; the rest is 0. The steps lie in the blend in, at the full weight and in the blend out. The
    // chest is not here: its limits use the sine of the system, which may differ in the last bit.
    const BEFORE: [(u32, &str, [f32; 3]); 5] = [
        (
            125,
            "right_upper_arm",
            [0.205_394_98, 0.978_679_2, 8.668_798],
        ),
        (
            125,
            "right_forearm",
            [0.393_834_95, 0.919_181_17, 13.247_705],
        ),
        (
            155,
            "right_upper_arm",
            [0.624_897_3, 0.780_706_94, -1.864_982_5],
        ),
        (
            155,
            "right_forearm",
            [0.543_834_8, 0.839_192_33, -14.298_207],
        ),
        (
            180,
            "right_upper_arm",
            [0.472_394_3, 0.881_387_35, -6.107_382_3],
        ),
    ];
    let body = human();
    let track = punch_over_walk(&body, 0.3);
    for (step, part, [y, w, speed]) in BEFORE {
        let pose = track.pose(time(step)).expect("a pose");
        let want = JointState {
            rotation: [0.0, y, 0.0, w],
            angular_velocity: [0.0, speed, 0.0],
        };
        assert_eq!(state(&body, &pose, part), want, "{part}, step {step}");
    }
}
