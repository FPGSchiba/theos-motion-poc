//! The plan file `scenes/r1.sweep.ron`: which scenes to run and which values to try.
//!
//! It is read by `motion sweep` only and is no contract, like the joint map of `motion-import`.

use serde::Deserialize;

use super::check;
use super::read::read;
use super::setting::Setting;
use crate::DriveError;

/// The one version of the plan file there is.
pub(super) const VERSION: u32 = 1;

/// What a sweep runs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// The version of the file; it has to be 1.
    pub version: u32,
    /// The scenes every setting of the grid runs on, as paths from the repository root.
    pub grid_scenes: Vec<String>,
    /// The other fixed scenes, run once at the best setting.
    pub other_scenes: Vec<String>,
    /// The punches.
    pub punch: PunchPlan,
    /// The values of the grid.
    pub grid: Grid,
}

/// The punches: one scene run from several steps on.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PunchPlan {
    /// The punch scene, as a path from the repository root.
    pub scene: String,
    /// The part that strikes.
    pub part: String,
    /// The step the last clip of the scene starts at in the first run.
    pub first_start: u32,
    /// The number of runs; each starts one step later than the one before.
    pub starts: u32,
}

/// The values tried for every setting; the grid is all their combinations.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    /// The heights the hips are held at, in m.
    pub hip_height: Vec<f64>,
    /// The stiffnesses of the lift, in N/m.
    pub stiffness: Vec<f64>,
    /// The damping of the lift is its stiffness times this, in s.
    pub damping_per_stiffness: f64,
    /// The most forces the lift pushes up with, in N.
    pub max_up_force: Vec<f64>,
    /// The most forces it pushes sideways with, in N.
    pub max_side_force: Vec<f64>,
    /// The most torques it keeps the body upright with, in N·m.
    pub max_upright_torque: Vec<f64>,
}

impl Plan {
    /// Reads and checks a plan.
    ///
    /// # Errors
    /// [`DriveError::Plan`] for text that is not a plan (it stops at the first fault, with its key
    /// and line), or for a plan that breaks a rule (every broken rule is reported, with its key).
    pub fn parse(text: &str) -> Result<Self, DriveError> {
        let plan: Self = read(text).map_err(|problem| DriveError::Plan {
            problems: vec![problem],
        })?;
        let problems = check::plan(&plan);
        if problems.is_empty() {
            Ok(plan)
        } else {
            Err(DriveError::Plan { problems })
        }
    }

    /// The fixed scenes, as the plan names them: the scenes of the grid, the others, the punch
    /// scene.
    #[must_use]
    pub fn scenes(&self) -> Vec<&str> {
        self.grid_scenes
            .iter()
            .chain(&self.other_scenes)
            .chain(std::iter::once(&self.punch.scene))
            .map(String::as_str)
            .collect()
    }
}

impl Grid {
    /// Every setting of the grid. `hip_height` is the outermost loop, then `stiffness`,
    /// `max_up_force`, `max_side_force` and `max_upright_torque`.
    #[must_use]
    pub fn settings(&self) -> Vec<Setting> {
        let mut settings = Vec::new();
        for &hip_height in &self.hip_height {
            for &stiffness in &self.stiffness {
                for &max_up_force in &self.max_up_force {
                    for &max_side_force in &self.max_side_force {
                        for &max_upright_torque in &self.max_upright_torque {
                            settings.push(Setting {
                                hip_height,
                                stiffness,
                                damping: stiffness * self.damping_per_stiffness,
                                max_up_force,
                                max_side_force,
                                max_upright_torque,
                            });
                        }
                    }
                }
            }
        }
        settings
    }
}
