//! The ground of a scene, and the heights of a bumpy one (§6.6).
//!
//! The heights are computed here, not by the simulation, so that the simulation and a viewer
//! agree without sharing Rapier. Every grid point gets an independent height from `SplitMix64`.

use serde::{Deserialize, Serialize};

use crate::checks::Checks;
use crate::error::FormatError;

/// The most cells a bumpy ground may have along one side, so that a small file cannot ask for
/// terabytes of heights.
pub const MAX_CELLS: u32 = 4096;

/// How far `size / cell` may be from a whole number.
const CELL_TOLERANCE: f64 = 1e-3;

/// The ground a scene stands on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Ground {
    /// A plane at `y = 0`.
    Flat {
        /// The friction of the ground; a contact has the mean of the two sides.
        friction: f32,
    },
    /// A square grid of random heights around the origin.
    Bumpy {
        /// The friction of the ground.
        friction: f32,
        /// Every height is within ±`height`, in m.
        height: f32,
        /// The side of one cell, in m.
        cell: f32,
        /// The side of the whole ground, in m: a whole number of cells.
        size: f32,
        /// The seed of the generator that gives the heights.
        seed: u64,
    },
}

/// The heights of a bumpy ground on a grid of `(cells + 1)²` points.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightGrid {
    /// How many cells the grid has along each side.
    pub cells: usize,
    /// The side of one cell, in m.
    pub cell: f32,
    /// The height of every point in m: `z` from the lowest in the outer loop, `x` in the inner.
    pub heights: Vec<f32>,
}

impl HeightGrid {
    /// The height of the point `x` along the first axis and `z` along the second, both counted
    /// from the corner at `-size/2`; none outside the grid.
    #[must_use]
    pub fn at(&self, x: usize, z: usize) -> Option<f32> {
        let side = self.cells + 1;
        if x >= side || z >= side {
            return None;
        }
        self.heights.get(z * side + x).copied()
    }
}

/// How many cells a ground of side `size` has when its cells have the side `cell`: the whole
/// number `size / cell` is within 1e-3 of, from 1 to [`MAX_CELLS`]. None for anything else,
/// including NaN, infinity and sizes or cells that are not positive.
///
/// The validator and [`heights`] both use this.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is a whole number from 1 to 4096 by the checks just before"
)]
pub fn cell_count(cell: f32, size: f32) -> Option<usize> {
    let ratio = f64::from(size) / f64::from(cell);
    let whole = ratio.round();
    let fits = cell > 0.0
        && size > 0.0
        && ratio.is_finite()
        && (1.0..=f64::from(MAX_CELLS)).contains(&whole)
        && (ratio - whole).abs() <= CELL_TOLERANCE;
    fits.then_some(whole as usize)
}

/// Adds the problems of a ground to `checks`, with paths below `ground`.
pub(crate) fn check(checks: &mut Checks, ground: &Ground) {
    match ground {
        Ground::Flat { friction } => checks.not_negative("ground.Flat.friction", *friction),
        Ground::Bumpy {
            friction,
            height,
            cell,
            size,
            ..
        } => {
            checks.not_negative("ground.Bumpy.friction", *friction);
            checks.not_negative("ground.Bumpy.height", *height);
            checks.positive("ground.Bumpy.cell", *cell);
            checks.positive("ground.Bumpy.size", *size);
            if cell.is_finite() && *cell > 0.0 && size.is_finite() && *size > 0.0 {
                checks.require(
                    cell_count(*cell, *size).is_some(),
                    "ground.Bumpy.size",
                    "must be a whole number of cells, from 1 to 4096",
                );
            }
        }
    }
}

/// The heights of a ground: none for a flat one, otherwise a grid of `(cells + 1)²` points.
///
/// Point `k` takes the `k`-th output `u` of `SplitMix64` started at the ground's seed; its height is
/// `(2·(u >> 11)·2⁻⁵³ − 1)·height`, computed in `f64`. The points go with `z` from `-size/2`
/// upwards in the outer loop and `x` likewise in the inner one.
///
/// # Errors
/// [`FormatError::Invalid`] when the ground breaks a rule of §6.6; nothing is allocated then.
pub fn heights(ground: &Ground) -> Result<Option<HeightGrid>, FormatError> {
    let mut checks = Checks::new();
    check(&mut checks, ground);
    checks.finish()?;
    let Ground::Bumpy {
        height,
        cell,
        size,
        seed,
        ..
    } = ground
    else {
        return Ok(None);
    };
    let cells = cell_count(*cell, *size).unwrap_or(0);
    let count = (cells + 1) * (cells + 1);
    let mut heights = Vec::with_capacity(count);
    heights.extend(SplitMix64(*seed).take(count).map(|u| height_of(u, *height)));
    Ok(Some(HeightGrid {
        cells,
        cell: *cell,
        heights,
    }))
}

/// `(2·(u >> 11)·2⁻⁵³ − 1)·height`, in `f64`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "`u >> 11` has 53 bits, which f64 holds exactly; the height is stored as f32"
)]
fn height_of(u: u64, height: f32) -> f32 {
    let unit = 2.0 * (u >> 11) as f64 * (-53f64).exp2() - 1.0;
    (unit * f64::from(height)) as f32
}

/// The generator of Vigna's `SplitMix64`.
#[derive(Debug, Clone)]
pub(crate) struct SplitMix64(pub u64);

impl Iterator for SplitMix64 {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Some(z ^ (z >> 31))
    }
}

#[cfg(test)]
mod tests;
