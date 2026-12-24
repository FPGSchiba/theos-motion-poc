//! The records of an episode and the way they are tagged in the stream.

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use crate::body::Body;
use crate::conditions::Conditions;
use crate::envelope::{Envelope, FormatName, FormatVersion};
use crate::physics::PhysicsSettings;
use crate::scene::Scene;

/// The first record: everything needed to replay the episode alone.
///
/// Body and scene are as simulated, after any randomisation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    /// Always `"episode"`.
    pub format: FormatName<Self>,
    /// Always 1.
    pub version: FormatVersion<Self>,
    /// The body, whole.
    pub body: Body,
    /// The scene, whole.
    pub scene: Scene,
    /// The SHA-256 of each clip of the scene, in order.
    pub clips: Vec<ClipHash>,
    /// What drove the motors, such as a policy file and its hash.
    pub controller: String,
    /// What tells this episode from the others of a sweep, such as the control delay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditions: Option<Conditions>,
    /// The physics settings the episode ran with.
    pub physics: PhysicsSettings,
    /// The full git commit of the code that ran it.
    pub commit: String,
    /// The names of the reward terms; every step has one number per name.
    pub rewards: Vec<String>,
    /// The state of every part, in body order, before step 0.
    pub start: Vec<PartState>,
}

/// The hash of a clip file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipHash {
    /// 64 lower-case hex digits.
    pub sha256: String,
}

/// The state of one part in the world.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartState {
    /// The centre of the part, in m.
    pub position: [f32; 3],
    /// The rotation, `[x, y, z, w]`.
    pub rotation: [f32; 4],
    /// The velocity of the centre, in m/s.
    pub velocity: [f32; 3],
    /// The angular velocity, in rad/s.
    pub angular_velocity: [f32; 3],
}

/// One physics step. Every state in it is the one at the end of the step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The number of the step, counted from 0.
    pub step: u32,
    /// The state of every part, in body order, at the end of the step.
    pub parts: Vec<PartState>,
    /// The motor targets used during the step, in the order of the axis list of the body.
    pub targets: Vec<Target>,
    /// The force and torque the helper applied to the pelvis during the step.
    pub helper: HelperWrench,
    /// The contacts with an impulse above 0.
    pub contacts: Vec<Contact>,
    /// One number per reward name of the header, as added to the return.
    pub rewards: Vec<f32>,
}

/// The target of one motor axis.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// The target angle, in rad.
    pub angle: f32,
    /// The target velocity, in rad/s.
    pub velocity: f32,
}

/// The force and torque of the helper, in the world.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelperWrench {
    /// The force, in N.
    pub force: [f32; 3],
    /// The torque, in N·m.
    pub torque: [f32; 3],
}

/// A contact of one step.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    /// The index of the part; for a contact between two parts, the lower one.
    pub part: u32,
    /// What it touches.
    pub other: ContactOther,
    /// The point of contact in the world, in m.
    pub point: [f32; 3],
    /// The normal, from `other` to `part`.
    pub normal: [f32; 3],
    /// The impulse along the normal over the step, in N·s.
    pub impulse: f32,
}

/// What a part touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContactOther {
    /// The ground.
    Ground,
    /// The part with this index.
    Part(u32),
}

/// The last record: how many steps there were and why the episode ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    /// How many steps the stream holds.
    pub steps: u32,
    /// Why the episode ended.
    pub reason: EndReason,
}

/// Why an episode ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndReason {
    /// The scene's duration was over.
    Finished,
    /// The body fell.
    Fell,
    /// Whoever ran it stopped it.
    Stopped,
}

/// A record as the writer puts it into the stream: a map with one key, the tag.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Record<'a> {
    Header(&'a Header),
    Step(&'a Step),
    End(&'a End),
}

/// The first record as the reader sees it at first: only its `format` and `version`.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Opening {
    Header(Envelope<Header>),
}

/// The first record as the reader takes it once the envelope is right.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum OpeningHeader {
    Header(Header),
}

/// Any record after the first. A second header is read as nothing, to be refused.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Incoming {
    Header(IgnoredAny),
    Step(Step),
    End(End),
}
