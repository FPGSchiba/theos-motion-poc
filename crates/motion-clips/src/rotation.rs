//! Rotation vectors and the few rotation functions the clips need, in `f64`.
//!
//! Every sine, cosine and arc function comes from `libm`, so the result is the same on every
//! machine. Only `+ - * /` and `sqrt` come from the standard library.

use glam::{DQuat, DVec3};

/// Below this length (rad) a rotation vector uses a series, not the closed form.
const SMALL: f64 = 1e-5;

/// The rotation that turns by the vector's length about the vector (a rotation vector, in rad).
#[must_use]
pub fn exp(vector: DVec3) -> DQuat {
    let angle = vector.length();
    let half = 0.5 * angle;
    let scale = if angle < SMALL {
        0.5 - angle * angle / 48.0
    } else {
        libm::sin(half) / angle
    };
    let v = vector * scale;
    DQuat::from_xyzw(v.x, v.y, v.z, libm::cos(half))
}

/// The rotation vector of `q` the short way round: its length is at most π, and `q` and `-q` give
/// the same vector.
#[must_use]
pub fn log(q: DQuat) -> DVec3 {
    let q = if q.w < 0.0 { -q } else { q };
    let v = DVec3::new(q.x, q.y, q.z);
    let sine = v.length();
    let scale = if sine < SMALL {
        let ratio = sine / q.w;
        2.0 / q.w * (1.0 - ratio * ratio / 3.0)
    } else {
        2.0 * libm::atan2(sine, q.w) / sine
    };
    v * scale
}

/// The angle of `q` in rad, between 0 and π: the length of [`log`].
#[must_use]
pub fn angle(q: DQuat) -> f64 {
    log(q).length()
}

/// The rotation about the Y axis by `angle` rad.
#[must_use]
pub fn about_y(angle: f64) -> DQuat {
    let half = 0.5 * angle;
    DQuat::from_xyzw(0.0, libm::sin(half), 0.0, libm::cos(half))
}

/// The twist of `q` about Y, in (-π, π]: `2·atan2(y, w)` of `q` or `-q`, whichever has `w ≥ 0`.
#[must_use]
pub fn yaw(q: DQuat) -> f64 {
    let (y, w) = if q.w < 0.0 { (-q.y, -q.w) } else { (q.y, q.w) };
    let twist = 2.0 * libm::atan2(y, w);
    if twist <= -std::f64::consts::PI {
        twist + std::f64::consts::TAU
    } else {
        twist
    }
}

/// A quaternion `[x, y, z, w]` of a file as a rotation of length 1.
#[must_use]
pub fn quat(q: [f32; 4]) -> DQuat {
    DQuat::from_xyzw(
        f64::from(q[0]),
        f64::from(q[1]),
        f64::from(q[2]),
        f64::from(q[3]),
    )
    .normalize()
}

/// A rotation as the `[x, y, z, w]` of a file.
#[must_use]
pub fn array(q: DQuat) -> [f32; 4] {
    [narrow(q.x), narrow(q.y), narrow(q.z), narrow(q.w)]
}

/// A vector as the three numbers of a file.
#[must_use]
pub fn array3(v: DVec3) -> [f32; 3] {
    [narrow(v.x), narrow(v.y), narrow(v.z)]
}

/// A vector of a file in `f64`.
#[must_use]
pub fn vec3(v: [f32; 3]) -> DVec3 {
    DVec3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "f32 is the precision of every file; this is the one place that narrows"
)]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 1e-12;

    fn axis() -> DVec3 {
        DVec3::new(0.3, -0.5, 0.8).normalize()
    }

    #[test]
    fn log_undoes_exp() {
        for length in [0.0, 1e-9, 1e-3, 1.0, 3.1] {
            let v = axis() * length;
            assert!((log(exp(v)) - v).length() < TOLERANCE, "length {length}");
        }
    }

    #[test]
    fn log_of_minus_q_is_log_of_q() {
        let q = exp(axis() * 2.0);
        assert!((log(-q) - log(q)).length() < TOLERANCE);
    }

    #[test]
    fn log_of_identity_is_zero() {
        assert_eq!(log(DQuat::IDENTITY), DVec3::ZERO);
    }

    #[test]
    fn half_turn_has_length_pi() {
        let q = exp(axis() * std::f64::consts::PI);
        assert!((angle(q) - std::f64::consts::PI).abs() < TOLERANCE);
    }

    #[test]
    fn yaw_undoes_about_y() {
        for a in [-3.0, -1.0, 0.0, 0.2, 2.5, std::f64::consts::PI] {
            assert!((yaw(about_y(a)) - a).abs() < TOLERANCE, "angle {a}");
            assert!(
                (yaw(-about_y(a)) - a).abs() < TOLERANCE,
                "negated, angle {a}"
            );
        }
    }

    #[test]
    fn the_series_and_the_closed_form_meet() {
        let below = exp(axis() * (SMALL * 0.999));
        let above = exp(axis() * (SMALL * 1.001));
        assert!((log(below).length() - SMALL * 0.999).abs() < 1e-15);
        assert!((log(above).length() - SMALL * 1.001).abs() < 1e-15);
    }
}
