//! Driving a doll with clips: the stage a scene is played on, the track that says what the doll
//! should be doing at any time, and the run of a scene.
//!
//! [`Stage`] is a scene with its body and clips loaded; nothing but [`Stage::load`] and
//! [`Stage::of_scene`] reads files. [`Track`] gives the pose of the clips of a stage at an episode
//! time. [`Driver`] turns the track, the helper and the shoves into the controls of a step, and
//! [`episode::run`] runs a stage from its start to its end. The crate never depends on a viewer.

pub mod clips;
mod driver;
pub mod episode;
mod error;
pub mod helper;
mod shoves;
mod stage;
pub mod sweep;
mod track;

pub use clips::LoadedClip;
pub use driver::Driver;
pub use error::DriveError;
pub use shoves::Shoves;
pub use stage::Stage;
pub use track::{BLEND_SECONDS, LayerTimes, Track};
