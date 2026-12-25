//! Playing clips: rotation vectors, the sampler that turns a retargeted clip into target angles
//! and angular velocities for any time, and the poses it gives.
//!
//! [`PlacedClip`] lays the first clip of a scene in the scene (`PlacedClip::first`, `sample`,
//! `sample_held`), and [`part_states`] gives the state of every part of a body for a pose.
//!
//! The crate has no network and no file access. A [`ClipSampler`] is an immutable value, so many
//! environments can share one.

mod curve;
mod cycle;
mod error;
mod parts;
mod placing;
mod pose;
pub mod rotation;
mod sampler;

pub use error::ClipError;
pub use parts::part_states;
pub use placing::PlacedClip;
pub use pose::{ExactJoint, ExactPose, ExactRoot, JointState, Pose, RootState};
pub use sampler::ClipSampler;
