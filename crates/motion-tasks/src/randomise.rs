//! The randomised body: friction, mass of every part and strength of every motor axis.

use motion_formats::body::{self, Body};
use rand_chacha::ChaCha8Rng;

use crate::{Range, TaskError};

/// The shared ranges of a body, independent of any task.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyRanges {
    /// The friction every part gets.
    pub friction: Range,
    /// The factor on the mass of a part.
    pub mass_scale: Range,
    /// The factor on stiffness, damping and maximum torque of a joint axis.
    pub motor_scale: Range,
}

/// A body drawn from the ranges.
#[derive(Clone, Debug, PartialEq)]
pub struct Randomised {
    /// The body with the drawn masses, motors and friction.
    pub body: Body,
    /// The friction every part has.
    pub friction: f32,
}

/// Draws friction, then one mass factor per part, then one motor factor per axis (in joint, then axis
/// order), and nothing else. Sets `friction` on every part.
///
/// # Errors
/// [`TaskError::Format`] when the result is not a valid body.
pub fn body(
    base: &Body,
    ranges: &BodyRanges,
    rng: &mut ChaCha8Rng,
) -> Result<Randomised, TaskError> {
    let mut body = base.clone();
    #[expect(clippy::cast_possible_truncation, reason = "bodies store f32")]
    let friction = ranges.friction.draw(rng) as f32;
    for part in &mut body.parts {
        #[expect(clippy::cast_possible_truncation, reason = "bodies store f32")]
        let factor = ranges.mass_scale.draw(rng) as f32;
        part.mass *= factor;
        part.friction = friction;
    }
    for axis in body
        .joints
        .iter_mut()
        .flat_map(|joint| joint.axes.iter_mut())
    {
        #[expect(clippy::cast_possible_truncation, reason = "bodies store f32")]
        let factor = ranges.motor_scale.draw(rng) as f32;
        axis.motor.stiffness *= factor;
        axis.motor.damping *= factor;
        axis.motor.max_torque *= factor;
    }
    body::validate(&body)?;
    Ok(Randomised { body, friction })
}

/// The mass of the whole body in kg.
#[must_use]
pub fn total_mass(body: &Body) -> f64 {
    body.parts.iter().map(|part| f64::from(part.mass)).sum()
}
