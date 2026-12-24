//! The physics settings every run records (`docs/contracts/results.md`, §6.8): what the simulation
//! sets, so that a result, a recording or a policy can be compared with the world that loads it.
//!
//! The settings are part of the episode and results formats, so their serde code does not depend
//! on JSON: it is the derived one and works for `MessagePack` as well. They also have a JSON text of
//! their own, [`PhysicsSettings::to_json`], which is a value without `format` and `version`.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::checks::Checks;
use crate::error::FormatError;
use crate::text::{self, JsonStyle};

/// How joints are solved: the two joint sets of Rapier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JointKind {
    /// Impulse joints (`ImpulseJointSet`).
    Impulse,
    /// Multibody joints (`MultibodyJointSet`).
    Multibody,
}

/// The settings the simulation sets; every other setting of Rapier stays at the default of the
/// recorded version. The validator describes what ran: it does not require the values of G1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicsSettings {
    /// The version of `rapier3d` that ran, such as `0.36.1`.
    pub rapier_version: String,
    /// The enabled cargo features of `rapier3d`, with `default` replaced by the features it lists
    /// and without those that another enabled feature turns on; sorted, each once. It is compared
    /// with `==`: for 0.36.1 with its defaults it is `["dim3", "f32", "std"]`, as `std` turns on
    /// `alloc`.
    pub features: Vec<String>,
    /// Steps per second; `dt` is its inverse (`IntegrationParameters::dt`).
    pub steps_per_second: u32,
    /// The gravity in m/s², as given to the physics pipeline.
    pub gravity: [f32; 3],
    /// Which joint set the body's joints are in.
    pub joints: JointKind,
    /// `IntegrationParameters::num_solver_iterations`.
    pub solver_iterations: u32,
    /// `IntegrationParameters::num_internal_pgs_iterations`.
    pub internal_pgs_iterations: u32,
    /// `IntegrationParameters::num_internal_stabilization_iterations`.
    pub stabilization_iterations: u32,
    /// `IntegrationParameters::warmstart_joints`.
    pub warmstart_joints: bool,
    /// `IntegrationParameters::max_ccd_substeps`.
    pub max_ccd_substeps: u32,
}

impl PhysicsSettings {
    /// Checks the rules of §6.8 and reports every broken one; paths are relative to the settings.
    ///
    /// # Errors
    /// [`FormatError::Invalid`] with one problem per broken rule.
    pub fn validate(&self) -> Result<(), FormatError> {
        let mut checks = Checks::new();
        checks.not_empty("rapier_version", &self.rapier_version);
        for (index, feature) in self.features.iter().enumerate() {
            let at = format_args!("features[{index}]");
            checks.not_empty(at, feature);
            if let Some(before) = index.checked_sub(1).map(|i| &self.features[i]) {
                checks.require(feature > before, at, "must be sorted and listed once");
            }
        }
        checks.require(
            self.steps_per_second > 0,
            "steps_per_second",
            "must be above 0",
        );
        checks.finite("gravity", &self.gravity);
        checks.require(
            self.solver_iterations > 0,
            "solver_iterations",
            "must be above 0",
        );
        checks.finish()
    }

    /// The length of one step in seconds: `1 / steps_per_second`.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "steps per second is far below 2^24, which f32 holds exactly"
    )]
    pub fn dt(&self) -> f32 {
        1.0 / self.steps_per_second as f32
    }

    /// The keys in which the two settings differ, in the order of the file.
    ///
    /// Both values are taken apart without `..`, so a new field does not compile until it is
    /// compared here.
    #[must_use]
    pub fn differences(&self, other: &Self) -> Vec<&'static str> {
        let Self {
            rapier_version,
            features,
            steps_per_second,
            gravity,
            joints,
            solver_iterations,
            internal_pgs_iterations,
            stabilization_iterations,
            warmstart_joints,
            max_ccd_substeps,
        } = self;
        let Self {
            rapier_version: other_rapier_version,
            features: other_features,
            steps_per_second: other_steps_per_second,
            gravity: other_gravity,
            joints: other_joints,
            solver_iterations: other_solver_iterations,
            internal_pgs_iterations: other_internal_pgs_iterations,
            stabilization_iterations: other_stabilization_iterations,
            warmstart_joints: other_warmstart_joints,
            max_ccd_substeps: other_max_ccd_substeps,
        } = other;
        [
            ("rapier_version", rapier_version != other_rapier_version),
            ("features", features != other_features),
            (
                "steps_per_second",
                steps_per_second != other_steps_per_second,
            ),
            ("gravity", vectors_differ(gravity, other_gravity)),
            ("joints", joints != other_joints),
            (
                "solver_iterations",
                solver_iterations != other_solver_iterations,
            ),
            (
                "internal_pgs_iterations",
                internal_pgs_iterations != other_internal_pgs_iterations,
            ),
            (
                "stabilization_iterations",
                stabilization_iterations != other_stabilization_iterations,
            ),
            (
                "warmstart_joints",
                warmstart_joints != other_warmstart_joints,
            ),
            (
                "max_ccd_substeps",
                max_ccd_substeps != other_max_ccd_substeps,
            ),
        ]
        .into_iter()
        .filter_map(|(key, differs)| differs.then_some(key))
        .collect()
    }

    /// The JSON text of the settings on one line: a value of its own, without `format` and
    /// `version`. The trainer stores it unchanged beside a policy and Rust compares it on loading.
    ///
    /// # Errors
    /// [`FormatError::Invalid`] when the settings are not valid.
    pub fn to_json(&self) -> Result<String, FormatError> {
        self.validate()?;
        text::save_json(self, JsonStyle::Compact)
    }

    /// Reads settings from their JSON text and validates them. Unknown keys and text after the
    /// value are refused.
    ///
    /// # Errors
    /// [`FormatError::Parse`] for text that is not settings, [`FormatError::Invalid`] for a broken
    /// rule.
    pub fn from_json(text: &str) -> Result<Self, FormatError> {
        let settings = text::read_json::<Self>(text)?;
        settings.validate()?;
        Ok(settings)
    }
}

/// Whether two vectors differ the way `!=` says: a NaN differs from everything.
fn vectors_differ(a: &[f32; 3], b: &[f32; 3]) -> bool {
    a.iter()
        .zip(b)
        .any(|(x, y)| x.partial_cmp(y) != Some(Ordering::Equal))
}
