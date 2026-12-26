//! The few quaternion operations the observation needs. A quaternion is `[x, y, z, w]`, as in every
//! file. `motion_formats` keeps its own copies private, so these are the tasks' own (a dozen lines
//! that a crate such as `glam` would not shorten enough to be a dependency).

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

/// The vector `v` turned by the unit quaternion `q`.
pub(crate) fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let turned = multiply(multiply(q, [v[0], v[1], v[2], 0.0]), conjugate(q));
    [turned[0], turned[1], turned[2]]
}

/// The vector `v` of the world seen from a frame turned by `q`.
pub(crate) fn rotate_inverse(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    rotate(conjugate(q), v)
}
