//! The committed synthetic clips of `crates/motion-cli/tests/fixtures/imitation-data` are the
//! clips of `synthetic.rs`: Python and the CLI read the files, the Rust tests build them in code.

use std::path::Path;

use motion_clips::{ClipSampler, Pose};
use motion_formats::clip::{self, Clip};

use crate::synthetic::{human, punch, walk};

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
