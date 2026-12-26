//! The physics settings: G1, the world they make, and the version and features of Rapier.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::Command;

use cargo_metadata::MetadataCommand;
use motion_formats::physics::{JointKind, PhysicsSettings};
use motion_sim::SimError;
use motion_sim::settings::{self, RAPIER_FEATURES, RAPIER_VERSION};
use rapier3d::prelude::{ColliderBuilder, IntegrationParameters, RigidBodyBuilder, Vector};

// AC: MP-02.3
#[test]
fn the_standard_settings_are_those_of_g1() {
    let standard = settings::standard();
    let rapier = IntegrationParameters::default();
    assert_eq!(standard.steps_per_second, 60);
    assert_eq!(standard.gravity, [0.0, -9.81, 0.0]);
    assert_eq!(standard.joints, JointKind::Impulse);
    assert_eq!(standard.solver_iterations, 8);
    // Decision 0014: two internal PGS iterations, not Rapier's default.
    assert_eq!(standard.internal_pgs_iterations, 2);
    assert_eq!(
        standard.stabilization_iterations as usize,
        rapier.num_internal_stabilization_iterations
    );
    assert_eq!(standard.warmstart_joints, rapier.warmstart_joints);
    assert_eq!(standard.max_ccd_substeps as usize, rapier.max_ccd_substeps);
    assert!(standard.validate().is_ok());
}

/// Settings in which every number differs from the standard ones.
fn changed() -> PhysicsSettings {
    let standard = settings::standard();
    PhysicsSettings {
        steps_per_second: 30,
        gravity: [1.0, -3.0, 2.0],
        solver_iterations: 3,
        internal_pgs_iterations: standard.internal_pgs_iterations + 2,
        stabilization_iterations: standard.stabilization_iterations + 3,
        warmstart_joints: !standard.warmstart_joints,
        max_ccd_substeps: standard.max_ccd_substeps + 4,
        ..standard
    }
}

fn assert_world_has(settings: &PhysicsSettings) {
    let world = settings::physics_world(settings).expect("the settings are runnable");
    let parameters = &world.integration_parameters;
    let steps = f32::from(u16::try_from(settings.steps_per_second).expect("a small step rate"));
    assert!((parameters.dt - 1.0 / steps).abs() < 1e-9);
    assert_eq!(
        world.gravity,
        Vector::new(
            settings.gravity[0],
            settings.gravity[1],
            settings.gravity[2]
        )
    );
    assert_eq!(
        parameters.num_solver_iterations,
        settings.solver_iterations as usize
    );
    assert_eq!(
        parameters.num_internal_pgs_iterations,
        settings.internal_pgs_iterations as usize
    );
    assert_eq!(
        parameters.num_internal_stabilization_iterations,
        settings.stabilization_iterations as usize
    );
    assert_eq!(parameters.warmstart_joints, settings.warmstart_joints);
    assert_eq!(
        parameters.max_ccd_substeps,
        settings.max_ccd_substeps as usize
    );
}

// AC: MP-02.3
#[test]
fn the_world_has_the_settings() {
    assert_world_has(&settings::standard());
    assert_world_has(&changed());
}

// AC: MP-02.3
#[test]
fn a_ball_falls_as_far_in_60_steps_as_in_one_second() {
    let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
    let ball = world
        .bodies
        .insert(RigidBodyBuilder::dynamic().translation(Vector::new(0.0, 10.0, 0.0)));
    world
        .colliders
        .insert_with_parent(ColliderBuilder::ball(0.1), ball, &mut world.bodies);
    for _ in 0..60 {
        world.step();
    }
    let fallen = 10.0 - world.bodies[ball].translation().y;
    assert!((fallen - 4.905).abs() < 0.1, "fell {fallen} m");
}

fn refused_keys(settings: &PhysicsSettings) -> Vec<&'static str> {
    match settings::physics_world(settings) {
        Err(SimError::Settings { keys }) => keys,
        other => panic!("expected Settings, got {:?}", other.map(|_| "a world")),
    }
}

#[test]
fn other_versions_features_and_joints_are_refused_by_name() {
    let standard = settings::standard();
    let version = PhysicsSettings {
        rapier_version: "0.35.0".to_owned(),
        ..standard.clone()
    };
    let features = PhysicsSettings {
        features: vec!["dim3".to_owned(), "f32".to_owned(), "parallel".to_owned()],
        ..standard.clone()
    };
    let joints = PhysicsSettings {
        joints: JointKind::Multibody,
        ..standard.clone()
    };
    let all = PhysicsSettings {
        rapier_version: version.rapier_version.clone(),
        features: features.features.clone(),
        joints: JointKind::Multibody,
        ..standard
    };
    assert_eq!(refused_keys(&version), ["rapier_version"]);
    assert_eq!(refused_keys(&features), ["features"]);
    assert_eq!(refused_keys(&joints), ["joints"]);
    assert_eq!(refused_keys(&all), ["rapier_version", "features", "joints"]);
}

#[test]
fn invalid_settings_are_refused() {
    let invalid = PhysicsSettings {
        steps_per_second: 0,
        ..settings::standard()
    };
    assert!(matches!(
        settings::physics_world(&invalid),
        Err(SimError::Format(_))
    ));
}

/// The host triple, from `rustc -vV`.
fn host_triple() -> String {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    let output = Command::new(rustc).arg("-vV").output().expect("rustc runs");
    String::from_utf8(output.stdout)
        .expect("rustc writes UTF-8")
        .lines()
        .find_map(|line| line.strip_prefix("host: ").map(str::to_owned))
        .expect("rustc names its host")
}

/// Every feature the given ones turn on, themselves included. Entries of the feature table that
/// are not features of the package (`dep:x`, `crate/feature`) are not followed.
fn closure(table: &BTreeMap<String, Vec<String>>, start: &BTreeSet<String>) -> BTreeSet<String> {
    let mut all = start.clone();
    let mut open: Vec<String> = start.iter().cloned().collect();
    while let Some(feature) = open.pop() {
        for turned_on in table.get(&feature).into_iter().flatten() {
            if table.contains_key(turned_on) && all.insert(turned_on.clone()) {
                open.push(turned_on.clone());
            }
        }
    }
    all
}

#[test]
fn the_version_and_features_are_those_cargo_resolved() {
    let metadata = MetadataCommand::new()
        .manifest_path(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .other_options(vec![
            "--locked".to_owned(),
            "--offline".to_owned(),
            "--filter-platform".to_owned(),
            host_triple(),
        ])
        .exec()
        .expect("cargo metadata runs on the locked, fetched dependencies");
    let resolve = metadata.resolve.expect("the metadata has a resolve");
    let rapier_ids: Vec<_> = metadata
        .packages
        .iter()
        .filter(|package| package.name == "rapier3d")
        .map(|package| &package.id)
        .collect();
    assert_eq!(rapier_ids.len(), 1, "exactly one rapier3d: {rapier_ids:?}");
    let node = resolve
        .nodes
        .iter()
        .find(|node| &node.id == rapier_ids[0])
        .expect("rapier3d is resolved");
    let package = metadata
        .packages
        .iter()
        .find(|package| package.id == node.id)
        .expect("the node has a package");

    let table: BTreeMap<String, Vec<String>> = package.features.clone();
    let enabled: BTreeSet<String> = node.features.iter().map(ToString::to_string).collect();
    let without_default: BTreeSet<String> = enabled
        .iter()
        .filter(|f| *f != "default")
        .cloned()
        .collect();
    // What the other enabled features turn on, not counting themselves.
    let turned_on: BTreeSet<String> = without_default
        .iter()
        .flat_map(|feature| {
            closure(&table, &BTreeSet::from([feature.clone()]))
                .into_iter()
                .filter(move |f| f != feature)
        })
        .collect();
    let reduced: Vec<String> = without_default.difference(&turned_on).cloned().collect();

    assert_eq!(package.version.to_string(), RAPIER_VERSION);
    assert_eq!(reduced, RAPIER_FEATURES);
}
