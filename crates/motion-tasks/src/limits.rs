//! The ranges of MP-09.1, which every task keeps to: a range of a task's settings may be narrower
//! than its limit, never wider.

use crate::ranges::{Range, StepRange};

/// The ranges of MP-09.1: a range of the settings may be narrower than its limit, never wider.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Friction of the ground and the parts.
    pub friction: Range,
    /// Factor on the mass of every part.
    pub mass_scale: Range,
    /// Factor on the strength of every motor axis.
    pub motor_scale: Range,
    /// Control delay in steps (0 to 33 ms at 60 Hz).
    pub delay_steps: StepRange,
    /// Speed given to the shoved part, in m/s.
    pub shove_speed: Range,
    /// Time between shoves, in seconds.
    pub shove_interval: Range,
}

/// The limits of MP-09.1.
pub const LIMITS: Limits = Limits {
    friction: Range::new(0.4, 1.2),
    mass_scale: Range::new(0.85, 1.15),
    motor_scale: Range::new(0.85, 1.15),
    delay_steps: StepRange::new(0, 2),
    shove_speed: Range::new(0.3, 1.5),
    shove_interval: Range::new(3.0, 8.0),
};
