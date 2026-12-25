//! Euler angles of a BVH file as quaternions, in `f64` with `libm`.

use baozi_core::EulerOrder;
use glam::DQuat;

/// The rotation of angles `[x, y, z]` (rad) composed in `order`: for `Zxy`, `R(z) · R(x) · R(y)`.
pub(super) fn rotation(order: EulerOrder, angles: [f32; 3]) -> DQuat {
    let axes: [usize; 3] = match order {
        EulerOrder::Xyz => [0, 1, 2],
        EulerOrder::Xzy => [0, 2, 1],
        EulerOrder::Yxz => [1, 0, 2],
        EulerOrder::Yzx => [1, 2, 0],
        EulerOrder::Zxy => [2, 0, 1],
        EulerOrder::Zyx => [2, 1, 0],
    };
    let [a, b, c] = axes;
    let q = about(a, angles[a]) * about(b, angles[b]) * about(c, angles[c]);
    q.normalize()
}

/// The rotation about axis 0, 1 or 2 by `angle` rad.
fn about(axis: usize, angle: f32) -> DQuat {
    let half = 0.5 * f64::from(angle);
    let mut v = [0.0; 3];
    v[axis] = libm::sin(half);
    DQuat::from_xyzw(v[0], v[1], v[2], libm::cos(half))
}
