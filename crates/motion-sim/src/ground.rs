//! The ground as a collider (§6.5): a half-space or a heightfield.

use motion_formats::ground::{self, Ground, HeightGrid};
use rapier3d::prelude::{Array2, ColliderBuilder, ColliderHandle, PhysicsWorld, SharedShape};

use crate::convert::vector;
use crate::error::SimError;

/// Adds the ground to the world as a fixed collider and returns its handle.
///
/// `Flat` is the half-space at `y = 0`. `Bumpy` is a heightfield of the heights of
/// [`ground::heights`], rows along z and columns along x, `cells × cell` wide (`size` of the
/// scene, within the tolerance of the ground contract); there is nothing beyond its edge.
///
/// # Errors
/// [`SimError::Format`] when the ground breaks a rule of the ground contract.
pub fn insert(world: &mut PhysicsWorld, ground: &Ground) -> Result<ColliderHandle, SimError> {
    let shape = match ground::heights(ground)? {
        Some(grid) => heightfield(&grid),
        None => ColliderBuilder::new(SharedShape::halfspace(vector([0.0, 1.0, 0.0]))),
    };
    Ok(world.insert_collider(shape.friction(friction(ground)), None))
}

/// The friction of either kind of ground.
fn friction(ground: &Ground) -> f32 {
    match ground {
        Ground::Flat { friction } | Ground::Bumpy { friction, .. } => *friction,
    }
}

/// The heightfield of a grid.
///
/// The contract has `z` outside and `x` inside. Rapier's arrays are column by column, so its rows
/// are `z` and its columns `x`, and the data goes `x` outside and `z` inside: the transpose.
fn heightfield(grid: &HeightGrid) -> ColliderBuilder {
    let side = grid.cells + 1;
    let by_column: Vec<f32> = (0..side)
        .flat_map(|x| grid.heights.iter().skip(x).step_by(side).copied())
        .collect();
    let width = extent(grid.cells) * grid.cell;
    ColliderBuilder::heightfield(
        Array2::new(side, side, by_column),
        vector([width, 1.0, width]),
    )
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a grid has at most 4096 cells, which f32 holds exactly"
)]
fn extent(cells: usize) -> f32 {
    cells as f32
}
