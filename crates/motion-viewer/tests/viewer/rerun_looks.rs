//! Which entities a recording holds and how they look. Synthetic doll.

use std::collections::BTreeSet;

use motion_formats::episode::Header;
use motion_formats::ground::Ground;
use rerun::components::{
    AlbedoFactor, Color, FillMode, HalfSize3D, Length, Position3D, Radius, RotationQuat, Scalar,
    Translation3D, Vector3D,
};

use crate::episodes::{busy_step, record};
use crate::rows::{at, path, paths};
use crate::support::{close, doll_header};

/// The doll on flat ground, whose tiles have the origin as a corner.
fn on_flat_ground() -> Header {
    let mut header = doll_header();
    header.scene.ground = Ground::Flat { friction: 0.8 };
    header
}

// AC: MP-04.2
#[test]
fn a_recording_holds_every_entity_of_the_spec() {
    let header = on_flat_ground();
    let rows = record(&header, &[busy_step(&header, 0)]);
    let mut expected: BTreeSet<_> = [
        &["a"][..],
        &["a", "helper"],
        &["a", "contacts"],
        &["a", "plots", "helper_share"],
        &["a", "follow"],
        &["a", "log"],
    ]
    .into_iter()
    .map(path)
    .collect();
    for part in &header.body.parts {
        expected.insert(path(&["a", "body", &part.name]));
        expected.insert(path(&["a", "ghost", &part.name]));
    }
    let (ground, others): (BTreeSet<_>, BTreeSet<_>) = paths(&rows)
        .into_iter()
        .partition(|p| p.starts_with(&path(&["a", "ground"])));
    assert_eq!(others, expected);
    assert!(
        ground.contains(&path(&["a", "ground", "0_0"])),
        "{ground:?}"
    );
    assert!(
        ground.contains(&path(&["a", "ground", "-1_-1"])),
        "{ground:?}"
    );
}

// AC: MP-04.2
#[test]
fn the_shapes_have_the_looks_of_the_spec() {
    let header = doll_header();
    let rows = record(&header, &[busy_step(&header, 0)]);
    for (group, color) in [
        ("body", Color::from_rgb(90, 150, 230)),
        ("ghost", Color::from_unmultiplied_rgba(255, 170, 40, 70)),
    ] {
        let pelvis = &at(&rows, &["a", group, "pelvis"])[0];
        assert_eq!(
            pelvis.get::<HalfSize3D>("Boxes3D:half_sizes"),
            [HalfSize3D::from([0.15, 0.1, 0.1])]
        );
        assert_eq!(pelvis.get::<Color>("Boxes3D:colors"), [color]);
        assert_eq!(
            pelvis.get::<FillMode>("Boxes3D:fill_mode"),
            [FillMode::Solid]
        );
        let head = &at(&rows, &["a", group, "head"])[0];
        assert_eq!(
            head.get::<HalfSize3D>("Ellipsoids3D:half_sizes"),
            [HalfSize3D::from([0.1, 0.1, 0.1])]
        );
        assert_eq!(head.get::<Color>("Ellipsoids3D:colors"), [color]);
        assert_eq!(
            head.get::<FillMode>("Ellipsoids3D:fill_mode"),
            [FillMode::Solid]
        );
        let chest = &at(&rows, &["a", group, "chest"])[0];
        assert_eq!(
            chest.get::<Length>("Capsules3D:lengths"),
            [Length::from(0.3)]
        );
        assert_eq!(
            chest.get::<Radius>("Capsules3D:radii"),
            [Radius::from(0.12)]
        );
        assert_eq!(
            chest.get::<Translation3D>("Capsules3D:translations"),
            [Translation3D::from([0.0, -0.15, 0.0])]
        );
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(
            chest.get::<RotationQuat>("Capsules3D:quaternions"),
            [RotationQuat::from(rerun::Quaternion::from_xyzw([
                -half, 0.0, 0.0, half
            ]))]
        );
        assert_eq!(chest.get::<Color>("Capsules3D:colors"), [color]);
        assert_eq!(
            chest.get::<FillMode>("Capsules3D:fill_mode"),
            [FillMode::Solid]
        );
        // The pose of the part comes with its shape, in the same row.
        let position = chest.get::<Translation3D>("Transform3D:translation")[0].0.0;
        assert!(close(&position, &header.body.parts[1].position, 1e-5));
    }
}

// AC: MP-04.2
#[test]
fn arrows_points_and_ground_have_the_looks_of_the_spec() {
    let header = on_flat_ground();
    let rows = record(&header, &[busy_step(&header, 0)]);
    let helper = &at(&rows, &["a", "helper"])[0];
    assert_eq!(
        helper.get::<Color>("Arrows3D:colors"),
        [Color::from_rgb(230, 40, 40)]
    );
    assert_eq!(
        helper.get::<Radius>("Arrows3D:radii"),
        [Radius::from(0.015)]
    );
    let vector = helper.get::<Vector3D>("Arrows3D:vectors")[0];
    assert!((vector.y() - 0.5).abs() < 1e-4, "{vector:?}");

    // Both archetypes in one row: neither replaces a component of the other.
    let contacts = &at(&rows, &["a", "contacts"])[0];
    let green = Color::from_rgb(40, 200, 80);
    let point = Position3D::from([0.1, 0.0, 0.2]);
    assert_eq!(contacts.get::<Position3D>("Points3D:positions"), [point]);
    assert_eq!(contacts.get::<Color>("Points3D:colors"), [green]);
    assert_eq!(
        contacts.get::<Radius>("Points3D:radii"),
        [Radius::from(0.02)]
    );
    assert_eq!(contacts.get::<Position3D>("Arrows3D:origins"), [point]);
    assert_eq!(contacts.get::<Vector3D>("Arrows3D:vectors").len(), 1);
    assert_eq!(contacts.get::<Color>("Arrows3D:colors"), [green]);
    assert_eq!(
        contacts.get::<Radius>("Arrows3D:radii"),
        [Radius::from(0.01)]
    );

    let ground = at(&rows, &["a", "ground", "0_0"]);
    assert_eq!(ground.len(), 1);
    assert!(ground[0].times.is_empty(), "static");
    assert_eq!(
        ground[0].get::<AlbedoFactor>("Mesh3D:albedo_factor"),
        [AlbedoFactor::from([120, 120, 110])]
    );
    let corners = ground[0].get::<Position3D>("Mesh3D:vertex_positions").len();
    assert_eq!(corners, 9);
    assert!(ground[0].has("Mesh3D:triangle_indices"));
    assert!(ground[0].has("Mesh3D:vertex_normals"));

    let root = at(&rows, &["a"]);
    assert_eq!(root.len(), 1);
    assert!(root[0].times.is_empty(), "static");
    assert_eq!(
        root[0].get::<rerun::components::ViewCoordinates>("ViewCoordinates:xyz"),
        [rerun::components::ViewCoordinates::RUB]
    );
    let share = &at(&rows, &["a", "plots", "helper_share"])[0];
    assert!((share.get::<Scalar>("Scalars:scalars")[0].0.0 - 0.5).abs() < 1e-4);
}
