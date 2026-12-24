//! The human body of `bodies/human.body.ron` against the tables of the P02 spec, section 5.

use motion_formats::body::{Axis, Body, Joint, Part, Role, Shape};

use crate::support::human;

/// Tolerance for numbers the file writes with at most 7 decimals.
const TOLERANCE: f32 = 1e-5;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= TOLERANCE
}

fn part<'a>(body: &'a Body, name: &str) -> &'a Part {
    body.parts
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("no part {name}"))
}

fn joint<'a>(body: &'a Body, name: &str) -> &'a Joint {
    body.joints
        .iter()
        .find(|j| j.name == name)
        .unwrap_or_else(|| panic!("no joint {name}"))
}

fn roles(part: &Part) -> Vec<Role> {
    part.roles.clone().unwrap_or_default()
}

fn mirror_name(name: &str) -> String {
    name.replacen("left_", "right_", 1)
}

fn mirror_x(v: [f32; 3]) -> [f32; 3] {
    [-v[0], v[1], v[2]]
}

fn same(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| close(*x, y))
}

/// The lowest y of a part's shape, which is axis aligned.
fn lowest(part: &Part) -> f32 {
    let y = part.position[1];
    match &part.shape {
        Shape::Box { half_extents } => y - half_extents[1],
        Shape::Capsule {
            axis: Axis::Y,
            half_length,
            radius,
        } => y - half_length - radius,
        Shape::Ball { radius } | Shape::Capsule { radius, .. } => y - radius,
    }
}

// AC: MP-02.2
#[test]
fn the_human_loads_with_15_parts_of_about_70_kg() {
    let body = human();
    assert_eq!(body.parts.len(), 15);
    assert_eq!(body.joints.len(), 14);
    assert_eq!(body.axis_count(), 32);
    let mass: f32 = body.parts.iter().map(|p| p.mass).sum();
    assert!((68.0..=72.0).contains(&mass), "mass is {mass}");
}

// AC: MP-02.2
#[test]
fn left_and_right_mirror_each_other() {
    let body = human();
    let mut lefts = 0;
    for left in body.parts.iter().filter(|p| p.name.starts_with("left_")) {
        lefts += 1;
        let right = part(&body, &mirror_name(&left.name));
        assert_eq!(left.shape, right.shape, "{}", left.name);
        assert!(close(left.mass, right.mass), "{}", left.name);
        assert!(close(left.friction, right.friction), "{}", left.name);
        assert_eq!(roles(left), roles(right), "{}", left.name);
        assert!(
            same(mirror_x(left.position), right.position),
            "{}",
            left.name
        );
    }
    assert_eq!(lefts, 6);

    let mut lefts = 0;
    for left in body.joints.iter().filter(|j| j.name.starts_with("left_")) {
        lefts += 1;
        let right = joint(&body, &mirror_name(&left.name));
        let swap = |name: &str| {
            if name.starts_with("left_") {
                mirror_name(name)
            } else {
                name.to_owned()
            }
        };
        assert_eq!(right.parent, swap(&left.parent), "{}", left.name);
        assert_eq!(right.child, swap(&left.child), "{}", left.name);
        assert!(same(mirror_x(left.anchor), right.anchor), "{}", left.name);
        assert_eq!(left.axes.len(), right.axes.len(), "{}", left.name);
        for (l, r) in left.axes.iter().zip(&right.axes) {
            let at = format!("{} {:?}", left.name, l.axis);
            assert_eq!(l.axis, r.axis, "{at}");
            assert_eq!(l.motor, r.motor, "{at}");
            if l.axis == Axis::X {
                assert!(close(l.limits.min, r.limits.min), "{at}");
                assert!(close(l.limits.max, r.limits.max), "{at}");
            } else {
                assert!(close(-l.limits.max, r.limits.min), "{at}");
                assert!(close(-l.limits.min, r.limits.max), "{at}");
            }
        }
    }
    assert_eq!(lefts, 6);
}

// AC: MP-02.2
#[test]
fn the_lowest_point_is_on_the_ground() {
    let body = human();
    let lowest = body.parts.iter().map(lowest).fold(f32::INFINITY, f32::min);
    assert!(lowest.abs() < 1e-6, "the lowest point is at y = {lowest}");
}

type PartRow = (&'static str, Shape, f32, [f32; 3], &'static [Role]);

fn part_table() -> Vec<PartRow> {
    let capsule = |axis, half_length, radius| Shape::Capsule {
        axis,
        half_length,
        radius,
    };
    let cuboid = |x, y, z| Shape::Box {
        half_extents: [x, y, z],
    };
    vec![
        (
            "pelvis",
            cuboid(0.14, 0.09, 0.09),
            7.8,
            [0.0, 0.97, 0.0],
            &[Role::Pelvis],
        ),
        (
            "chest",
            capsule(Axis::Y, 0.12, 0.13),
            22.6,
            [0.0, 1.27, 0.0],
            &[Role::Chest],
        ),
        (
            "head",
            Shape::Ball { radius: 0.11 },
            4.9,
            [0.0, 1.64, 0.02],
            &[Role::Head],
        ),
        (
            "left_upper_arm",
            capsule(Axis::X, 0.095, 0.045),
            1.9,
            [0.33, 1.42, 0.0],
            &[],
        ),
        (
            "left_forearm",
            capsule(Axis::X, 0.09, 0.038),
            1.13,
            [0.603, 1.42, 0.0],
            &[],
        ),
        (
            "left_hand",
            Shape::Ball { radius: 0.045 },
            0.43,
            [0.788, 1.42, 0.0],
            &[Role::Striker],
        ),
        (
            "left_thigh",
            capsule(Axis::Y, 0.15, 0.065),
            9.9,
            [0.09, 0.72, 0.0],
            &[],
        ),
        (
            "left_shin",
            capsule(Axis::Y, 0.155, 0.05),
            3.0,
            [0.09, 0.295, 0.0],
            &[],
        ),
        (
            "left_foot",
            cuboid(0.045, 0.035, 0.125),
            0.96,
            [0.09, 0.035, 0.055],
            &[Role::Foot],
        ),
    ]
}

/// A joint of the spec's table: name, parent, child, anchor, axes with limits in degrees,
/// stiffness and max torque.
type JointRow = (
    &'static str,
    &'static str,
    &'static str,
    [f32; 3],
    &'static [(Axis, f32, f32)],
    f32,
    f32,
);

const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

fn joint_table() -> Vec<JointRow> {
    vec![
        (
            "spine",
            "pelvis",
            "chest",
            [0.0, 1.07, 0.0],
            &[
                (Axis::X, -45.0, 75.0),
                (Axis::Y, -50.0, 50.0),
                (Axis::Z, -40.0, 40.0),
            ],
            1000.0,
            200.0,
        ),
        (
            "neck",
            "chest",
            "head",
            [0.0, 1.51, 0.0],
            &[
                (Axis::X, -50.0, 50.0),
                (Axis::Y, -70.0, 70.0),
                (Axis::Z, -40.0, 40.0),
            ],
            100.0,
            50.0,
        ),
        (
            "left_shoulder",
            "chest",
            "left_upper_arm",
            [0.19, 1.42, 0.0],
            &[
                (Axis::X, -170.0, 80.0),
                (Axis::Y, -170.0, 80.0),
                (Axis::Z, -130.0, 100.0),
            ],
            400.0,
            100.0,
        ),
        (
            "left_elbow",
            "left_upper_arm",
            "left_forearm",
            [0.473, 1.42, 0.0],
            &[(Axis::Y, -150.0, 0.0)],
            300.0,
            70.0,
        ),
        (
            "left_wrist",
            "left_forearm",
            "left_hand",
            [0.743, 1.42, 0.0],
            &[(Axis::Y, -60.0, 60.0), (Axis::Z, -60.0, 60.0)],
            50.0,
            20.0,
        ),
        (
            "left_hip",
            "pelvis",
            "left_thigh",
            [0.09, 0.93, 0.0],
            &[
                (Axis::X, -120.0, 30.0),
                (Axis::Y, -45.0, 45.0),
                (Axis::Z, -45.0, 45.0),
            ],
            500.0,
            200.0,
        ),
        (
            "left_knee",
            "left_thigh",
            "left_shin",
            [0.09, 0.51, 0.0],
            &[(Axis::X, 0.0, 150.0)],
            500.0,
            150.0,
        ),
        (
            "left_ankle",
            "left_shin",
            "left_foot",
            [0.09, 0.08, 0.0],
            &[
                (Axis::X, -30.0, 50.0),
                (Axis::Y, -30.0, 30.0),
                (Axis::Z, -30.0, 30.0),
            ],
            400.0,
            90.0,
        ),
    ]
}

#[test]
fn the_human_is_the_table_of_the_spec() {
    let body = human();

    let rows = part_table();
    // Every left and middle part, and nothing else on the left or in the middle.
    let sided = |p: &&Part| !p.name.starts_with("right_");
    assert_eq!(body.parts.iter().filter(sided).count(), rows.len());
    for (name, shape, mass, position, row_roles) in rows {
        let p = part(&body, name);
        assert_eq!(p.shape, shape, "{name}");
        assert!(close(p.mass, mass), "{name}");
        assert!(same(p.position, position), "{name}");
        assert!(close(p.friction, 0.8), "{name}");
        assert_eq!(roles(p), row_roles, "{name}");
    }
    for p in &body.parts {
        assert!(close(p.friction, 0.8), "{}", p.name);
    }

    let rows = joint_table();
    let sided = |j: &&Joint| !j.name.starts_with("right_");
    assert_eq!(body.joints.iter().filter(sided).count(), rows.len());
    for (name, parent, child, anchor, axes, stiffness, max_torque) in rows {
        let j = joint(&body, name);
        assert_eq!(j.parent, parent, "{name}");
        assert_eq!(j.child, child, "{name}");
        assert!(same(j.anchor, anchor), "{name}");
        assert!(j.frame.is_none(), "{name}");
        // The axes come in the order X, Y, Z.
        let order: Vec<Axis> = ALL
            .into_iter()
            .filter(|a| axes.iter().any(|r| r.0 == *a))
            .collect();
        assert_eq!(
            j.axes.iter().map(|a| a.axis).collect::<Vec<_>>(),
            order,
            "{name}"
        );
        for (axis, min, max) in axes {
            let a = j.axes.iter().find(|a| a.axis == *axis).expect("the axis");
            let at = format!("{name} {axis:?}");
            assert!(close(a.limits.min, min.to_radians()), "{at} min");
            assert!(close(a.limits.max, max.to_radians()), "{at} max");
            assert!(close(a.motor.stiffness, stiffness), "{at} stiffness");
            assert!(close(a.motor.damping, stiffness / 10.0), "{at} damping");
            assert!(close(a.motor.max_torque, max_torque), "{at} max torque");
        }
    }
}
