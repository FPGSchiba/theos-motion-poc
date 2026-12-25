//! The cubic curves between the frames of a track (§5.3 of the P03 spec).
//!
//! Positions are a cubic Hermite curve. Rotations are `q_k · exp(r(u))` with `r` a cubic Hermite
//! curve in the rotation vector, so the angular velocity is the exact derivative of the rotation.
//! Intervals are numbered from 0 and `u` runs from 0 to 1 within one.

use glam::{DQuat, DVec3};

use crate::rotation::{exp, log};

/// Below this angle (rad) the Jacobians use a series.
const SMALL: f64 = 1e-4;

/// The Hermite weights of `(p_k, h·v_k, p_{k+1}, h·v_{k+1})` at `u`, and their derivatives by `u`.
fn weights(u: f64) -> ([f64; 4], [f64; 4]) {
    let (u2, u3) = (u * u, u * u * u);
    (
        [
            2.0 * u3 - 3.0 * u2 + 1.0,
            u3 - 2.0 * u2 + u,
            -2.0 * u3 + 3.0 * u2,
            u3 - u2,
        ],
        [
            6.0 * u2 - 6.0 * u,
            3.0 * u2 - 4.0 * u + 1.0,
            -6.0 * u2 + 6.0 * u,
            3.0 * u2 - 2.0 * u,
        ],
    )
}

/// `J(r)·x`, the map from the speed of a rotation vector to the angular velocity in the rotation's
/// own frame.
pub(crate) fn jacobian(r: DVec3, x: DVec3) -> DVec3 {
    let theta = r.length();
    let (a, b) = if theta < SMALL {
        let t2 = theta * theta;
        (0.5 - t2 / 24.0, 1.0 / 6.0 - t2 / 120.0)
    } else {
        (
            (1.0 - libm::cos(theta)) / (theta * theta),
            (theta - libm::sin(theta)) / (theta * theta * theta),
        )
    };
    let rx = r.cross(x);
    x - a * rx + b * r.cross(rx)
}

/// `J⁻¹(r)·x`, the way back from an angular velocity in the own frame to the speed of the vector.
pub(crate) fn jacobian_inverse(r: DVec3, x: DVec3) -> DVec3 {
    let theta = r.length();
    let c = if theta < SMALL {
        1.0 / 12.0 + theta * theta / 720.0
    } else {
        let half = 0.5 * theta;
        1.0 / (theta * theta) - libm::cos(half) / (2.0 * theta * libm::sin(half))
    };
    let rx = r.cross(x);
    x + 0.5 * rx + c * r.cross(rx)
}

/// The position of a track: a cubic Hermite curve through its knots.
#[derive(Debug, Clone)]
pub(crate) struct PositionCurve {
    points: Vec<DVec3>,
    velocities: Vec<DVec3>,
    step: f64,
}

impl PositionCurve {
    /// A curve through `points` with the given velocity at every knot; `step` is `1/rate`.
    pub(crate) fn new(points: Vec<DVec3>, velocities: Vec<DVec3>, step: f64) -> Self {
        debug_assert_eq!(points.len(), velocities.len());
        Self {
            points,
            velocities,
            step,
        }
    }

    /// The knot velocities of a track: the mean of the two intervals beside a knot, the one
    /// interval at an end. `before` is the knot before the first one, for a track that goes on.
    pub(crate) fn velocities(points: &[DVec3], before: Option<DVec3>, step: f64) -> Vec<DVec3> {
        let last = points.len() - 1;
        (0..points.len())
            .map(|k| match (k, k == last) {
                (0, _) => before.map_or((points[1] - points[0]) / step, |b| {
                    (points[1] - b) / (2.0 * step)
                }),
                (_, true) => (points[last] - points[last - 1]) / step,
                _ => (points[k + 1] - points[k - 1]) / (2.0 * step),
            })
            .collect()
    }

    /// The position and the velocity in interval `k` at `u`.
    pub(crate) fn eval(&self, interval: usize, u: f64) -> (DVec3, DVec3) {
        let (w, dw) = weights(u);
        let step = self.step;
        let (from, to) = (self.points[interval], self.points[interval + 1]);
        let slope0 = self.velocities[interval] * step;
        let slope1 = self.velocities[interval + 1] * step;
        (
            w[0] * from + w[1] * slope0 + w[2] * to + w[3] * slope1,
            (dw[0] * from + dw[1] * slope0 + dw[2] * to + dw[3] * slope1) / step,
        )
    }
}

/// The rotation of a track.
#[derive(Debug, Clone)]
pub(crate) struct RotationCurve {
    knots: Vec<DQuat>,
    /// `d_k = log(inv(q_k)·q_{k+1})`, one per interval.
    steps: Vec<DVec3>,
    /// The angular velocity at every knot, in the knot's own frame.
    velocities: Vec<DVec3>,
    step: f64,
}

impl RotationCurve {
    /// A curve through `knots`. When `looped`, the last knot leads on to the first, so the first
    /// knot's velocity looks at the last interval too and the last knot has the first one's.
    pub(crate) fn new(knots: Vec<DQuat>, looped: bool, step: f64) -> Self {
        let steps: Vec<DVec3> = knots
            .windows(2)
            .map(|pair| log(pair[0].inverse() * pair[1]))
            .collect();
        let last = steps.len();
        let mut velocities: Vec<DVec3> = (0..=last)
            .map(|k| match (k, k == last) {
                (0, _) => steps[0] / step,
                (_, true) => steps[last - 1] / step,
                _ => (steps[k - 1] + steps[k]) / (2.0 * step),
            })
            .collect();
        if looped {
            let mean = (steps[last - 1] + steps[0]) / (2.0 * step);
            velocities[0] = mean;
            velocities[last] = mean;
        }
        Self {
            knots,
            steps,
            velocities,
            step,
        }
    }

    /// The rotation in interval `k` at `u`, and the angular velocity in its own frame.
    pub(crate) fn eval(&self, interval: usize, u: f64) -> (DQuat, DVec3) {
        let (w, dw) = weights(u);
        let step = self.step;
        let end = self.steps[interval];
        let slope0 = self.velocities[interval] * step;
        let slope1 = jacobian_inverse(end, self.velocities[interval + 1] * step);
        let vector = w[2] * end + w[1] * slope0 + w[3] * slope1;
        let rate = dw[2] * end + dw[1] * slope0 + dw[3] * slope1;
        (
            self.knots[interval] * exp(vector),
            jacobian(vector, rate) / step,
        )
    }
}
