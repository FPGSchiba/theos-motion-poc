//! Plain values of what is to be seen, and the maths that makes them; no viewer is involved.

mod ground;
mod pose;

pub use ground::{GroundTiles, Tile, TileId};
pub use pose::{CapsulePlacement, Pose, capsule_placement};
