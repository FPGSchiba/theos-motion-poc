//! The body format (`*.body.ron`): a doll made of parts joined in a tree, with the limits and
//! motors of every joint axis and the roles some parts play. See `docs/contracts/body.md`.

mod validate;

use serde::{Deserialize, Serialize};

use crate::envelope::{Format, FormatName, FormatVersion};
use crate::error::FormatError;
use crate::text;

pub use validate::validate;

/// A doll: its parts, which joints join them, and what each joint's motors do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    /// Always `"body"`.
    pub format: FormatName<Self>,
    /// Always 1.
    pub version: FormatVersion<Self>,
    /// The body's name.
    pub name: String,
    /// The parts. Their order is the order of "part 3" in every other format.
    pub parts: Vec<Part>,
    /// Pairs of part names that never touch each other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_contact: Option<Vec<(String, String)>>,
    /// The joints, which together make one tree of the parts.
    pub joints: Vec<Joint>,
}

/// One rigid part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// Unique within the body.
    pub name: String,
    /// The shape, centred on the part.
    pub shape: Shape,
    /// The mass in kg, spread evenly over the shape.
    pub mass: f32,
    /// The centre of the part in the rest pose, in m.
    pub position: [f32; 3],
    /// The friction of the part; a contact has the mean of the two sides.
    pub friction: f32,
    /// What the part is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<Role>>,
}

/// The shape of a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Shape {
    /// A capsule lying along `axis`.
    Capsule {
        /// The axis of the capsule.
        axis: Axis,
        /// Half the length of the straight part, in m.
        half_length: f32,
        /// The radius, in m.
        radius: f32,
    },
    /// A box with sides along the axes.
    Box {
        /// Half the size along each axis, in m.
        half_extents: [f32; 3],
    },
    /// A ball.
    Ball {
        /// The radius, in m.
        radius: f32,
    },
}

/// One of the three axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axis {
    /// The x axis.
    X,
    /// The y axis, up.
    Y,
    /// The z axis, forward.
    Z,
}

impl Axis {
    /// The place of the axis in a vector or the x, y, z of a quaternion.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }
}

/// What a part is for; metrics and rewards look for parts by their role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// The root of the body. Exactly one part has it.
    Pelvis,
    /// The upper body.
    Chest,
    /// The head.
    Head,
    /// A part that stands on the ground.
    Foot,
    /// A part that strikes.
    Striker,
}

/// A joint from a parent part to a child part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Joint {
    /// Unique within the body.
    pub name: String,
    /// The name of the part nearer the pelvis.
    pub parent: String,
    /// The name of the part further away.
    pub child: String,
    /// The point of the joint in the rest pose, in m.
    pub anchor: [f32; 3],
    /// A rotation that turns the joint's axes; the identity when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<[f32; 4]>,
    /// The axes the joint can turn about. An axis not listed is locked.
    pub axes: Vec<JointAxis>,
}

/// One axis a joint turns about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointAxis {
    /// The axis, in the frame of the joint.
    pub axis: Axis,
    /// How far the joint may turn, in rad.
    pub limits: Limits,
    /// The motor of the axis.
    pub motor: Motor,
}

/// The range of an axis, in rad. A range of exactly -π to π means no limit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    /// The lower end, at least -π.
    pub min: f32,
    /// The upper end, at most π, above `min`.
    pub max: f32,
}

/// The gains of a motor (Rapier's `ForceBased` model).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motor {
    /// N·m/rad.
    pub stiffness: f32,
    /// N·m·s/rad.
    pub damping: f32,
    /// The most torque the motor gives, in N·m.
    pub max_torque: f32,
}

impl Format for Body {
    const NAME: &'static str = "body";
    const VERSION: u32 = 1;
    const TYPE_NAME: &'static str = "Body";
}

/// Reads a body from RON text and validates it.
///
/// # Errors
/// A [`FormatError`] for a parse error, a wrong format or version, or a broken rule.
pub fn load(text: &str) -> Result<Body, FormatError> {
    let body = text::load_ron::<Body>(text)?;
    validate(&body)?;
    Ok(body)
}

/// Validates a body and writes it as RON text.
///
/// # Errors
/// A [`FormatError`] when the body is not valid.
pub fn save(body: &Body) -> Result<String, FormatError> {
    validate(body)?;
    text::save_ron(body)
}

impl Body {
    /// The place of the part called `name` in [`Body::parts`].
    #[must_use]
    pub fn part_index(&self, name: &str) -> Option<usize> {
        self.parts.iter().position(|part| part.name == name)
    }

    /// The place of the part with the role `Pelvis`.
    #[must_use]
    pub fn pelvis(&self) -> Option<usize> {
        self.parts.iter().position(|part| {
            part.roles
                .as_ref()
                .is_some_and(|roles| roles.contains(&Role::Pelvis))
        })
    }

    /// How many axes all joints have together: the length of the axis list of the other formats.
    #[must_use]
    pub fn axis_count(&self) -> usize {
        self.joints.iter().map(|joint| joint.axes.len()).sum()
    }

    /// The joint that has the part called `part` as its child; none for the pelvis.
    #[must_use]
    pub fn parent_joint(&self, part: &str) -> Option<&Joint> {
        self.joints.iter().find(|joint| joint.child == part)
    }
}
