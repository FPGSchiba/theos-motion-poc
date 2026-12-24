//! The ground as a collider (§6.5): a half-space or a heightfield.

use motion_formats::ground::{self, Ground};
use rapier3d::prelude::{Array2, ColliderBuilder, ColliderHandle, PhysicsWorld, SharedShape};

use crate::convert::vector;
use crate::error::SimError;

/// Adds the ground to the world as a fixed collider and returns its handle.
///
/// `Flat` is the half-space at `y = 0`. `Bumpy` is a heightfield of the heights of
/// [`ground::heights`], rows along z and columns along x, scaled to `size`; there is nothing
/// beyond its edge.
///
/// # Errors
/// [`SimError::Format`] when the ground breaks a rule of the ground contract.
pub fn insert(world: &mut PhysicsWorld, ground: &Ground) -> Result<ColliderHandle, SimError> {
    let grid = ground::heights(ground)?;
    let builder = match (ground, grid) {
        (Ground::Bumpy { friction, size, .. }, Some(grid)) => {
            let side = grid.cells + 1;
            let heights = Array2::from_fn(side, side, |z, x| grid.at(x, z).unwrap_or(0.0));
            ColliderBuilder::heightfield(heights, vector([*size, 1.0, *size])).friction(*friction)
        }
        (Ground::Flat { friction } | Ground::Bumpy { friction, .. }, _) => {
            ColliderBuilder::new(SharedShape::halfspace(vector([0.0, 1.0, 0.0])))
                .friction(*friction)
        }
    };
    Ok(world.insert_collider(builder, None))
}
