//! The shove schedule: timing, force and direction.

use motion_formats::body;
use motion_tasks::Range;
use motion_tasks::randomise::total_mass;
use motion_tasks::shoves::{SHOVE_PART, SHOVE_STEPS, ShoveRanges, schedule};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");
const DT: f64 = 1.0 / 60.0;
const STEPS: u32 = 1200;

fn ranges() -> ShoveRanges {
    ShoveRanges {
        speed: Range::new(0.3, 1.5),
        interval: Range::new(3.0, 8.0),
    }
}

fn shoves(seed: u64, steps: u32) -> Vec<motion_formats::scene::Shove> {
    let body = body::load(HUMAN).expect("loads");
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    schedule(&ranges(), &body, steps, DT, &mut rng)
}

// AC: MP-09.1
#[test]
fn timing_force_and_part_follow_the_settings() {
    let body = body::load(HUMAN).expect("loads");
    let mass = total_mass(&body);
    for seed in 0..500 {
        let list = shoves(seed, STEPS);
        let mut previous = 0_u32;
        for (i, s) in list.iter().enumerate() {
            assert!(s.start_step < STEPS);
            assert_eq!(s.part, SHOVE_PART);
            assert_eq!(s.steps, SHOVE_STEPS);
            let gap = f64::from(s.start_step - previous) * DT;
            if i == 0 {
                assert!(
                    f64::from(s.start_step) * DT <= 8.0 && f64::from(s.start_step + 1) * DT >= 3.0
                );
            } else {
                assert!(gap > 3.0 - 2.0 * DT && gap < 8.0 + 2.0 * DT, "gap {gap}");
            }
            previous = s.start_step;
            assert!(s.force[1].abs() < f32::EPSILON);
            let f = f64::from(s.force[0]).hypot(f64::from(s.force[2]));
            let speed = f * f64::from(SHOVE_STEPS) * DT / mass;
            assert!((0.3 - 1e-4..=1.5 + 1e-4).contains(&speed), "speed {speed}");
        }
    }
}

// AC: MP-09.1
#[test]
fn a_shove_may_start_in_the_last_six_steps() {
    let steps = 1200;
    let found = (0..5000).any(|seed| {
        shoves(seed, steps)
            .iter()
            .any(|s| s.start_step + SHOVE_STEPS > steps)
    });
    assert!(found, "no seed has a shove in the last 6 steps");
}

// AC: MP-09.1
#[test]
fn directions_spread_over_all_four_quadrants() {
    let mut counts = [0_u32; 4];
    let mut total = 0_u32;
    for seed in 0..500 {
        for s in shoves(seed, 3000) {
            let q = usize::from(s.force[0] >= 0.0) * 2 + usize::from(s.force[2] >= 0.0);
            counts[q] += 1;
            total += 1;
        }
    }
    assert!(total >= 2000, "only {total} shoves");
    for c in counts {
        let share = f64::from(c) / f64::from(total);
        assert!((0.20..=0.30).contains(&share), "share {share}");
    }
}
