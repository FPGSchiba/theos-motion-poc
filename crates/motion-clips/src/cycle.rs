//! What one cycle of a cyclic clip does to the root: it turns about Y and moves on. The cycles
//! after the first are that step applied again and again, in closed form.

use glam::{DQuat, DVec3};

use crate::pose::ExactRoot;
use crate::rotation::{about_y, yaw};

/// Below this `|sin(θ/2)|` the cycles do not turn, and `n` cycles move `n` times as far.
const STRAIGHT: f64 = 1e-12;

/// The turn `θ` about Y and the move `d` of one cycle: `T(p) = Ry(θ)·p + d`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cycle {
    theta: f64,
    shift: DVec3,
}

impl Cycle {
    /// The cycle from the first frame to the closing frame of the root.
    pub(crate) fn between(first: (DVec3, DQuat), last: (DVec3, DQuat)) -> Self {
        let theta = yaw(last.1 * first.1.inverse());
        let moved = about_y(theta) * first.0;
        let mut shift = last.0 - moved;
        shift.y = 0.0;
        Self { theta, shift }
    }

    /// The turn of `n` cycles.
    fn turn(self, n: f64) -> DQuat {
        about_y(n * self.theta)
    }

    /// The move of `n` cycles: `Σ Ry(jθ)·d` for `j < n`, in closed form.
    fn shift_after(self, n: f64) -> DVec3 {
        let half = 0.5 * self.theta;
        let sine = libm::sin(half);
        if sine.abs() < STRAIGHT {
            self.shift * n
        } else {
            about_y((n - 1.0) * half) * self.shift * (libm::sin(n * half) / sine)
        }
    }

    /// `T(p)`, where the next cycle starts.
    pub(crate) fn next_position(self, p: DVec3) -> DVec3 {
        about_y(self.theta) * p + self.shift
    }

    /// `T⁻¹(p)`, where the cycle before ended.
    pub(crate) fn previous_position(self, p: DVec3) -> DVec3 {
        about_y(-self.theta) * (p - self.shift)
    }

    /// `v` as the next cycle sees it.
    pub(crate) fn next_vector(self, v: DVec3) -> DVec3 {
        about_y(self.theta) * v
    }

    /// `q` as the next cycle has it.
    pub(crate) fn next_rotation(self, q: DQuat) -> DQuat {
        (about_y(self.theta) * q).normalize()
    }

    /// The root state of cycle `n` from its state within the first cycle.
    pub(crate) fn after(self, n: f64, state: ExactRoot) -> ExactRoot {
        let turn = self.turn(n);
        ExactRoot {
            position: turn * state.position + self.shift_after(n),
            rotation: (turn * state.rotation).normalize(),
            velocity: turn * state.velocity,
            angular_velocity: turn * state.angular_velocity,
        }
    }
}
