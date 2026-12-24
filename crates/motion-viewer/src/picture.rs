//! Plain values of what is to be seen, and the maths that makes them; no viewer is involved.

mod arrows;
mod ground;
mod notes;
mod painter;
mod pose;

pub use arrows::Arrow;
pub use ground::{GroundTiles, Tile, TileId};
pub use painter::{Painter, Picture};
pub use pose::{CapsulePlacement, Pose, capsule_placement};

/// A number computed in `f64` as the `f32` a viewer takes. The caller checks that the result is
/// finite where that matters: a value above the range of `f32` becomes infinite.
#[expect(
    clippy::cast_possible_truncation,
    reason = "narrowing is the point; callers check the result where it matters"
)]
pub(super) fn narrow(v: f64) -> f32 {
    v as f32
}
