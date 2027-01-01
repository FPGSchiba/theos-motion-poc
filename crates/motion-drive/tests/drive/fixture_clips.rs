//! The committed synthetic clips of `crates/motion-cli/tests/fixtures/imitation-data` are the
//! clips of `synthetic.rs`: Python and the CLI read the files, the Rust tests build them in code.

use std::path::Path;

use motion_clips::rotation::{angle, quat, vec3};
use motion_clips::{ClipSampler, Pose, part_states};
use motion_formats::clip::{self, Clip};

use crate::synthetic::{guard_punch, human, punch, walk};

const FOLDER: &str = "../motion-cli/tests/fixtures/imitation-data/clips";

fn committed(file: &str) -> Clip {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FOLDER)
        .join(file);
    let text = std::fs::read_to_string(&path).expect("the fixture is there");
    clip::load(&text).expect("a valid clip")
}

fn close(a: &[f32], b: &[f32]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-5)
}

fn same(a: &Pose, b: &Pose) -> bool {
    close(&a.root.position, &b.root.position)
        && close(&a.root.rotation, &b.root.rotation)
        && a.joints.iter().zip(&b.joints).all(|(x, y)| {
            close(&x.rotation, &y.rotation) && close(&x.angular_velocity, &y.angular_velocity)
        })
}

fn assert_same_motion(file: &str, built: &Clip) {
    let body = human();
    let from_file = ClipSampler::new(&committed(file), &body).expect("a sampler");
    let in_code = ClipSampler::new(built, &body).expect("a sampler");
    for k in 0..50 {
        let t = in_code.duration() * f64::from(k) / 49.0;
        assert!(
            same(&from_file.sample_held(t), &in_code.sample_held(t)),
            "{file} differs at {t} s"
        );
    }
}

// AC: MP-10.3
#[test]
fn the_committed_walk_is_the_synthetic_walk() {
    assert_same_motion("walk.clip.json", &walk(&human()));
}

// AC: MP-10.3
#[test]
fn the_committed_punch_is_the_synthetic_punch() {
    assert_same_motion("cross_right.clip.json", &punch(&human()));
}

// AC: MP-12.1
#[test]
fn the_committed_guard_punch_is_the_synthetic_guard_punch() {
    assert_same_motion("guard_punch.clip.json", &guard_punch(&human()));
}

/// The speed of the right hand relative to the pelvis in every frame of `clip`, in m/s.
fn hand_speeds(clip: &Clip) -> Vec<f64> {
    let body = human();
    let sampler = ClipSampler::new(clip, &body).expect("a sampler");
    let place = |part| body.part_index(part).expect("a part");
    let (hand, pelvis) = (place("right_hand"), place("pelvis"));
    (0..=144_u32)
        .map(|frame| {
            let pose = sampler.sample_held(f64::from(frame) / 60.0);
            let parts = part_states(&body, &pose).expect("states");
            (vec3(parts[hand].velocity) - vec3(parts[pelvis].velocity)).length()
        })
        .collect()
}

// AC: MP-12.1
#[test]
fn the_guard_punch_stands_still_and_is_fastest_at_frame_37() {
    let clip = guard_punch(&human());
    assert!(!clip.cyclic);
    assert_eq!(clip.source.title, "synthetic");
    assert_eq!(clip.frames(), 145);
    let speeds = hand_speeds(&clip);
    assert!(speeds[..32].iter().all(|speed| *speed < 1e-6), "{speeds:?}");
    assert!((5.0..=9.0).contains(&speeds[37]), "{} m/s", speeds[37]);
    let slower = |(frame, speed): (usize, &f64)| frame == 37 || *speed < speeds[37];
    assert!(speeds.iter().enumerate().all(slower), "{speeds:?}");
    // It returns from 1.0 to 1.5 s and ends in the guard it began with.
    assert!(speeds[44..60].iter().all(|speed| *speed < 1e-6));
    assert!(speeds[75] > 1.0, "{} m/s", speeds[75]);
    assert!(speeds[92..].iter().all(|speed| *speed < 1e-6));
    for track in &clip.joints {
        let turns = track.rotations.windows(2);
        let most = turns
            .map(|pair| angle(quat(pair[0]).inverse() * quat(pair[1])))
            .fold(0.0, f64::max);
        assert!(most <= 0.25, "{} turns by {most} rad", track.joint);
        let ends = [track.rotations[0], track.rotations[144]].map(quat);
        assert!(angle(ends[0].inverse() * ends[1]) < 1e-6, "{}", track.joint);
    }
}
