//! The scene format (`*.scene.ron`): a fixed scene to run a body in, with its ground, start,
//! clips, shoves and helper. See `docs/contracts/scene.md`.

mod validate;
mod with_body;

use serde::{Deserialize, Serialize};

use crate::envelope::{Format, FormatName, FormatVersion};
use crate::error::FormatError;
use crate::text;

pub use crate::ground::Ground;
pub use validate::validate;
pub use with_body::check_with_body;

/// A fixed scene: what is run, where, from which start, and what happens to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// Always `"scene"`.
    pub format: FormatName<Self>,
    /// Always 3 when written; 2 is read too.
    pub version: FormatVersion<Self>,
    /// The scene's name.
    pub name: String,
    /// The body file, from the repo root, with `/`.
    pub body: String,
    /// What the body stands on.
    pub ground: Ground,
    /// Where and how the body starts.
    pub start: Start,
    /// The clips to play; the first is the base and starts at step 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clips: Option<Vec<SceneClip>>,
    /// The pushes the body gets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shoves: Option<Vec<Shove>>,
    /// The settings of the helper; without them there is no helper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper: Option<HelperSettings>,
    /// The seed for everything random in the episode.
    pub seed: u64,
    /// The duration in physics steps.
    pub steps: u32,
}

/// Where and how the body starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    /// Where the pelvis starts: x and z, in m.
    pub position: [f32; 2],
    /// The turn about the vertical axis, in rad.
    pub yaw: f32,
    /// The pose the body starts in.
    pub pose: Pose,
}

/// The pose a body starts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pose {
    /// The rest pose of the body.
    Rest,
    /// The pose and velocities of the first clip at its `from`.
    Clip,
}

/// A clip played in the scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneClip {
    /// The clip file, relative to `data/`.
    pub file: String,
    /// The step the clip starts to play at.
    pub start_step: u32,
    /// Where in the clip it starts, in s; 0 when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f32>,
    /// A time at which the clip stands still until a step; only a later clip may have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<Hold>,
}

/// A clip that stands still at a time of its own until a step.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    /// The time in the clip at which it is held, in s; at least `from`.
    pub at: f32,
    /// The step from which the clip plays on; at least `start_step`, and it may lie beyond the
    /// end of the scene.
    pub until_step: u32,
}

/// A push on a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shove {
    /// The name of the part pushed.
    pub part: String,
    /// The first step of the push.
    pub start_step: u32,
    /// How many steps it lasts.
    pub steps: u32,
    /// The force in N, in world axes.
    pub force: [f32; 3],
}

/// The settings of the helper that holds the body up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelperSettings {
    /// The height it holds the hips at, in m.
    pub hip_height: f32,
    /// The stiffness of the lift, in N/m.
    pub stiffness: f32,
    /// The damping of the lift, in N·s/m.
    pub damping: f32,
    /// The stiffness of the sideways force, which pulls the pelvis along the clip, in N/m.
    pub side_stiffness: f32,
    /// The damping of the sideways force, in N·s/m.
    pub side_damping: f32,
    /// The stiffness that keeps the body upright, in N·m/rad.
    pub upright_stiffness: f32,
    /// The damping of the upright torque, in N·m·s/rad.
    pub upright_damping: f32,
    /// The most force it lifts with, in N.
    pub max_up_force: f32,
    /// The most force it pushes sideways with, in N.
    pub max_side_force: f32,
    /// The most torque it keeps the body upright with, in N·m.
    pub max_upright_torque: f32,
}

impl Format for Scene {
    const NAME: &'static str = "scene";
    const VERSION: u32 = 3;
    const OLDEST: u32 = 2;
    const TYPE_NAME: &'static str = "Scene";
}

/// Reads a scene from RON text and validates it.
///
/// # Errors
/// A [`FormatError`] for a parse error, a wrong format or version, or a broken rule.
pub fn load(text: &str) -> Result<Scene, FormatError> {
    let scene = text::load_ron::<Scene>(text)?;
    validate(&scene)?;
    Ok(scene)
}

/// Validates a scene and writes it as RON text.
///
/// # Errors
/// A [`FormatError`] when the scene is not valid.
pub fn save(scene: &Scene) -> Result<String, FormatError> {
    validate(scene)?;
    text::save_ron(scene)
}
