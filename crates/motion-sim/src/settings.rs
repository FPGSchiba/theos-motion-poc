//! The physics settings of the simulation (G1) and the Rapier world they make.

use motion_formats::physics::{JointKind, PhysicsSettings};
use rapier3d::prelude::{IntegrationParameters, PhysicsWorld};

use crate::convert::vector;
use crate::error::SimError;

/// The version of `rapier3d` this build runs. A test compares it with what cargo resolved.
pub const RAPIER_VERSION: &str = "0.36.1";

/// The cargo features of `rapier3d` this build runs, in the reduced form of the results contract.
/// A test compares them with what cargo resolved.
pub const RAPIER_FEATURES: &[&str] = &["dim3", "f32", "std"];

const STEPS_PER_SECOND: u32 = 60;
const GRAVITY: [f32; 3] = [0.0, -9.81, 0.0];
const SOLVER_ITERATIONS: u32 = 8;
/// Decision 0014: two internal PGS iterations instead of Rapier's one.
const INTERNAL_PGS_ITERATIONS: u32 = 2;

/// The settings of G1. `internal_pgs_iterations` is that of decision 0014; the three other keys
/// that G1 does not name are those of `IntegrationParameters::default()`.
#[must_use]
pub fn standard() -> PhysicsSettings {
    let rapier = IntegrationParameters::default();
    PhysicsSettings {
        rapier_version: RAPIER_VERSION.to_owned(),
        features: RAPIER_FEATURES.iter().map(|&f| f.to_owned()).collect(),
        steps_per_second: STEPS_PER_SECOND,
        gravity: GRAVITY,
        joints: JointKind::Impulse,
        solver_iterations: SOLVER_ITERATIONS,
        internal_pgs_iterations: INTERNAL_PGS_ITERATIONS,
        stabilization_iterations: usize_to_u32(rapier.num_internal_stabilization_iterations),
        warmstart_joints: rapier.warmstart_joints,
        max_ccd_substeps: usize_to_u32(rapier.max_ccd_substeps),
    }
}

/// An empty Rapier world that runs with the given settings.
///
/// # Errors
/// [`SimError::Format`] when the settings are invalid. [`SimError::Settings`] names every key this
/// build cannot run: `rapier_version`, `features` and `joints` (only impulse joints are built).
pub fn physics_world(settings: &PhysicsSettings) -> Result<PhysicsWorld, SimError> {
    settings.validate()?;
    let refused = refused_keys(settings);
    if !refused.is_empty() {
        return Err(SimError::Settings { keys: refused });
    }
    let integration_parameters = IntegrationParameters {
        dt: settings.dt(),
        num_solver_iterations: u32_to_usize(settings.solver_iterations),
        num_internal_pgs_iterations: u32_to_usize(settings.internal_pgs_iterations),
        num_internal_stabilization_iterations: u32_to_usize(settings.stabilization_iterations),
        warmstart_joints: settings.warmstart_joints,
        max_ccd_substeps: u32_to_usize(settings.max_ccd_substeps),
        ..IntegrationParameters::default()
    };
    Ok(PhysicsWorld {
        gravity: vector(settings.gravity),
        integration_parameters,
        ..PhysicsWorld::default()
    })
}

/// The keys of the settings that this build cannot run.
fn refused_keys(settings: &PhysicsSettings) -> Vec<&'static str> {
    let features_match = settings
        .features
        .iter()
        .map(String::as_str)
        .eq(RAPIER_FEATURES.iter().copied());
    [
        ("rapier_version", settings.rapier_version != RAPIER_VERSION),
        ("features", !features_match),
        ("joints", settings.joints != JointKind::Impulse),
    ]
    .into_iter()
    .filter_map(|(key, refused)| refused.then_some(key))
    .collect()
}

fn usize_to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn u32_to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}
