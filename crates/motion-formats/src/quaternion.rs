//! The few quaternion operations the formats need. A quaternion is `[x, y, z, w]`, as in every
//! file. Nothing here is a general maths library: a function exists when a format uses it.

/// The rotation that does nothing.
pub(crate) const IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// The product `a · b`: first `b`, then `a`.
pub(crate) fn multiply(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The inverse of a unit quaternion.
pub(crate) fn conjugate(q: [f32; 4]) -> [f32; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

/// `q` scaled to length 1; the identity for a quaternion of length 0 or one that is not finite.
pub(crate) fn normalise(q: [f32; 4]) -> [f32; 4] {
    let length = q.iter().map(|p| p * p).sum::<f32>().sqrt();
    if length.is_finite() && length > 0.0 {
        q.map(|p| p / length)
    } else {
        IDENTITY
    }
}

/// The same rotation with `w ≥ 0`: `q` and `-q` turn alike.
pub(crate) fn upper_half(q: [f32; 4]) -> [f32; 4] {
    if q[3] < 0.0 { q.map(|p| -p) } else { q }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF_TURN_Z: [f32; 4] = [0.0, 0.0, 1.0, 0.0];

    #[test]
    fn the_identity_changes_nothing() {
        let q = normalise([0.1, 0.2, 0.3, 0.9]);
        assert_eq!(multiply(IDENTITY, q), q);
        assert_eq!(multiply(q, IDENTITY), q);
    }

    #[test]
    fn a_rotation_times_its_conjugate_is_the_identity() {
        let q = normalise([0.1, -0.4, 0.3, 0.8]);
        let product = multiply(q, conjugate(q));
        for (got, want) in product.iter().zip(IDENTITY) {
            assert!((got - want).abs() < 1e-6, "{product:?}");
        }
    }

    #[test]
    fn two_quarter_turns_make_a_half_turn() {
        let quarter = normalise([0.0, 0.0, 1.0, 1.0]);
        let half = multiply(quarter, quarter);
        for (got, want) in half.iter().zip(HALF_TURN_Z) {
            assert!((got - want).abs() < 1e-6, "{half:?}");
        }
    }

    #[test]
    fn the_product_applies_the_right_factor_first() {
        // Quarter turns about X and about Y: the two orders differ in the sign of z.
        let x = normalise([1.0, 0.0, 0.0, 1.0]);
        let y = normalise([0.0, 1.0, 0.0, 1.0]);
        let xy = multiply(y, x);
        let yx = multiply(x, y);
        assert!(
            (xy[0] - 0.5).abs() < 1e-6 && (xy[1] - 0.5).abs() < 1e-6 && (xy[2] + 0.5).abs() < 1e-6
        );
        assert!(
            (yx[0] - 0.5).abs() < 1e-6 && (yx[1] - 0.5).abs() < 1e-6 && (yx[2] - 0.5).abs() < 1e-6
        );
    }

    #[test]
    fn normalise_gives_length_one_or_the_identity() {
        let q = normalise([2.0, 0.0, 0.0, 0.0]);
        assert_eq!(q, [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(normalise([0.0; 4]), IDENTITY);
        assert_eq!(normalise([f32::NAN, 0.0, 0.0, 1.0]), IDENTITY);
        assert_eq!(normalise([f32::INFINITY, 0.0, 0.0, 1.0]), IDENTITY);
    }

    #[test]
    fn upper_half_flips_only_a_negative_w() {
        assert_eq!(upper_half([0.0, 0.0, 0.6, -0.8]), [-0.0, -0.0, -0.6, 0.8]);
        assert_eq!(upper_half([0.0, 0.0, 0.6, 0.8]), [0.0, 0.0, 0.6, 0.8]);
    }
}
