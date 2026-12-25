//! Driving a doll with clips: the stage a scene is played on and the track that says what the
//! doll should be doing at any time.
//!
//! [`Stage`] is a scene with its body and clips loaded; nothing but [`Stage::load`] and
//! [`Stage::of_scene`] reads files. [`Track`] gives the pose of the clips of a stage at an episode
//! time. The crate never depends on a viewer.

pub mod clips;
mod error;
pub mod helper;
mod shoves;
mod stage;
mod track;

pub use clips::LoadedClip;
pub use error::DriveError;
pub use shoves::Shoves;
pub use stage::Stage;
pub use track::{BLEND_SECONDS, LayerTimes, Track};
