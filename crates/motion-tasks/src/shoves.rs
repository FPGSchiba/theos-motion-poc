//! The shoves of one episode: a push on the chest every few seconds, in a random horizontal direction.

use motion_formats::body::Body;
use motion_formats::scene::Shove;
use rand_chacha::ChaCha8Rng;

use crate::Range;
use crate::randomise::total_mass;

/// The part that is pushed.
pub const SHOVE_PART: &str = "chest";
/// How many steps a shove lasts.
pub const SHOVE_STEPS: u32 = 6;

/// The ranges of the shoves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShoveRanges {
    /// The speed change of the whole body, in m/s.
    pub speed: Range,
    /// The gap between two shoves (and before the first), in s.
    pub interval: Range,
}

/// The scene shoves of one episode: gaps of `interval` seconds from the start, each starting before
/// `steps`; a speed and an evenly spread horizontal direction per shove; part [`SHOVE_PART`],
/// [`SHOVE_STEPS`] steps, force `F = M·Δv/(6·dt)` with `M` the total mass of `body`.
///
/// Draws gap, speed, direction per shove, in time order.
pub fn schedule(
    ranges: &ShoveRanges,
    body: &Body,
    steps: u32,
    step_seconds: f64,
    rng: &mut ChaCha8Rng,
) -> Vec<Shove> {
    let mass = total_mass(body);
    let duration = f64::from(SHOVE_STEPS) * step_seconds;
    let tau = std::f64::consts::TAU;
    let mut shoves = Vec::new();
    let mut time = 0.0;
    loop {
        time += ranges.interval.draw(rng);
        // The nudge keeps a start at exactly 3 s from rounding down below the step of 3 s.
        let start = (time / step_seconds + 1e-9).floor();
        if !start.is_finite() || start >= f64::from(steps) {
            break;
        }
        let speed = ranges.speed.draw(rng);
        let angle = Range::new(0.0, tau).draw(rng);
        let force = mass * speed / duration;
        #[expect(clippy::cast_possible_truncation, reason = "the scene stores f32")]
        let force = [
            (force * libm::cos(angle)) as f32,
            0.0,
            (force * libm::sin(angle)) as f32,
        ];
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "0 <= start < steps"
        )]
        let start_step = start as u32;
        shoves.push(Shove {
            part: SHOVE_PART.to_owned(),
            start_step,
            steps: SHOVE_STEPS,
            force,
        });
    }
    shoves
}
