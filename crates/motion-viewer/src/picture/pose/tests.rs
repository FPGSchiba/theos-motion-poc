//! Tests of poses and capsule placement.

use super::*;

const IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

#[test]
fn a_pose_with_a_number_that_is_not_finite_is_not_drawable() {
    assert_eq!(Pose::drawable([f32::NAN, 0.0, 0.0], IDENTITY), None);
    assert_eq!(Pose::drawable([0.0, f32::INFINITY, 0.0], IDENTITY), None);
    assert_eq!(
        Pose::drawable([0.0; 3], [0.0, 0.0, f32::NEG_INFINITY, 1.0]),
        None
    );
    assert_eq!(Pose::drawable([0.0; 3], [0.0, f32::NAN, 0.0, 1.0]), None);
}

#[test]
fn a_rotation_of_length_zero_is_not_drawable() {
    assert_eq!(Pose::drawable([0.0; 3], [0.0; 4]), None);
}

#[test]
fn a_rotation_is_scaled_to_length_one() {
    let pose = Pose::drawable([1.0, 2.0, 3.0], [0.0, 0.0, 0.0, 2.0]).expect("drawable");
    assert_eq!(pose.position, [1.0, 2.0, 3.0]);
    assert_eq!(pose.rotation, IDENTITY);
}

#[test]
fn a_huge_rotation_is_scaled_without_overflow() {
    let pose = Pose::drawable([0.0; 3], [1e30, 0.0, 0.0, 1e30]).expect("drawable");
    let length: f32 = pose.rotation.iter().map(|v| v * v).sum::<f32>().sqrt();
    assert!((length - 1.0).abs() < 1e-6, "length {length}");
    assert!((pose.rotation[0] - FRAC_1_SQRT_2).abs() < 1e-6);
}

/// Turns `v` by the unit quaternion `q = [x, y, z, w]`.
fn rotate(quat: [f32; 4], vec: [f32; 3]) -> [f32; 3] {
    let [qx, qy, qz, qw] = quat;
    let u = [qx, qy, qz];
    let cross = |lhs: [f32; 3], rhs: [f32; 3]| {
        [
            lhs[1] * rhs[2] - lhs[2] * rhs[1],
            lhs[2] * rhs[0] - lhs[0] * rhs[2],
            lhs[0] * rhs[1] - lhs[1] * rhs[0],
        ]
    };
    let twice = cross(u, vec).map(|c| 2.0 * c);
    let cu = cross(u, twice);
    [
        vec[0] + qw * twice[0] + cu[0],
        vec[1] + qw * twice[1] + cu[1],
        vec[2] + qw * twice[2] + cu[2],
    ]
}

#[test]
fn the_two_ends_of_a_capsule_are_at_plus_and_minus_the_half_length_on_its_axis() {
    for axis in [Axis::X, Axis::Y, Axis::Z] {
        let placement = capsule_placement(axis, 0.3, 0.05);
        assert!((placement.length - 0.6).abs() < 1e-6);
        assert!((placement.radius - 0.05).abs() < 1e-9);
        for (along, expected) in [(0.0, -0.3), (placement.length, 0.3)] {
            let turned = rotate(placement.rotation, [0.0, 0.0, along]);
            let end: Vec<f32> = (0..3).map(|i| turned[i] + placement.offset[i]).collect();
            for (i, value) in end.iter().enumerate() {
                let want = if i == axis.index() { expected } else { 0.0 };
                assert!((value - want).abs() < 1e-6, "{axis:?} end {along}: {end:?}");
            }
        }
    }
}

#[test]
fn the_rotations_of_the_capsule_are_the_exact_values_of_the_spec() {
    let h = FRAC_1_SQRT_2;
    assert_eq!(
        capsule_placement(Axis::X, 1.0, 1.0).rotation,
        [0.0, h, 0.0, h]
    );
    assert_eq!(
        capsule_placement(Axis::Y, 1.0, 1.0).rotation,
        [-h, 0.0, 0.0, h]
    );
    assert_eq!(capsule_placement(Axis::Z, 1.0, 1.0).rotation, IDENTITY);
}
