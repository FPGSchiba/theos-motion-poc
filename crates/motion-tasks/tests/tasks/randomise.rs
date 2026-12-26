//! The randomised body: ranges reached, one factor per motor axis, determinism.

use motion_formats::body::{self, Body};
use motion_tasks::Range;
use motion_tasks::randomise::{self, BodyRanges};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");

fn human() -> Body {
    body::load(HUMAN).expect("the human body loads")
}

fn ranges() -> BodyRanges {
    BodyRanges {
        friction: Range::new(0.4, 1.2),
        mass_scale: Range::new(0.85, 1.15),
        motor_scale: Range::new(0.85, 1.15),
    }
}

fn draw(base: &Body, seed: u64) -> randomise::Randomised {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    randomise::body(base, &ranges(), &mut rng).expect("randomises")
}

fn ratios(low: &mut f64, high: &mut f64, value: f64) {
    *low = low.min(value);
    *high = high.max(value);
}

// AC: MP-09.1
#[test]
fn friction_mass_and_motors_stay_in_range_and_reach_both_ends() {
    let base = human();
    let (mut f_lo, mut f_hi) = (f64::MAX, f64::MIN);
    let (mut m_lo, mut m_hi) = (f64::MAX, f64::MIN);
    let (mut k_lo, mut k_hi) = (f64::MAX, f64::MIN);
    for seed in 0..500 {
        let out = draw(&base, seed);
        body::validate(&out.body).expect("valid");
        ratios(&mut f_lo, &mut f_hi, f64::from(out.friction));
        for (new, old) in out.body.parts.iter().zip(&base.parts) {
            assert!((new.friction - out.friction).abs() < f32::EPSILON);
            ratios(&mut m_lo, &mut m_hi, f64::from(new.mass / old.mass));
        }
        for (nj, oj) in out.body.joints.iter().zip(&base.joints) {
            for (na, oa) in nj.axes.iter().zip(&oj.axes) {
                let s = f64::from(na.motor.stiffness / oa.motor.stiffness);
                let d = f64::from(na.motor.damping / oa.motor.damping);
                let t = f64::from(na.motor.max_torque / oa.motor.max_torque);
                assert!(
                    (s - d).abs() < 1e-5 && (s - t).abs() < 1e-5,
                    "one factor per axis"
                );
                ratios(&mut k_lo, &mut k_hi, s);
            }
        }
    }
    let near = |lo: f64, hi: f64, r: Range| {
        let span = r.high - r.low;
        assert!(
            lo >= r.low - 1e-5 && hi <= r.high + 1e-5,
            "inside {lo} {hi}"
        );
        assert!(
            lo <= r.low + 0.02 * span && hi >= r.high - 0.02 * span,
            "reach {lo} {hi}"
        );
    };
    near(f_lo, f_hi, Range::new(0.4, 1.2));
    near(m_lo, m_hi, Range::new(0.85, 1.15));
    near(k_lo, k_hi, Range::new(0.85, 1.15));
}

// AC: MP-09.1
#[test]
fn the_same_seed_gives_the_same_body_and_two_seeds_differ() {
    let base = human();
    assert_eq!(draw(&base, 11).body, draw(&base, 11).body);
    assert_ne!(draw(&base, 11).body, draw(&base, 12).body);
}

// AC: MP-09.1
#[test]
fn total_mass_is_the_sum_of_the_parts() {
    let base = human();
    let sum: f64 = base.parts.iter().map(|p| f64::from(p.mass)).sum();
    assert!((randomise::total_mass(&base) - sum).abs() < 1e-9);
}
