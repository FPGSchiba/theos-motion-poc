//! The ground cut into tiles near a path (§6.4).

use std::collections::HashSet;
use std::ops::RangeInclusive;

use motion_formats::error::FormatError;
use motion_formats::ground::{Ground, HeightGrid, heights};

/// How near a tile must be to a point to be added, in m; a tile exactly this far is not.
const REACH: f64 = 2.0;
/// How far `2 / cell` may be above a whole number and still round down.
const CELL_TOLERANCE: f64 = 1e-3;
/// The flat ground is drawn this many 1 m cells from the origin, in every direction (10 km).
const FLAT_LIMIT: i32 = 10_000;

/// The place of a tile in the grid of tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    /// The tile along x.
    pub x: i32,
    /// The tile along z.
    pub z: i32,
}

/// A grey mesh of a part of the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// Which tile this is.
    pub id: TileId,
    /// The corners, `z` in the outer loop and `x` in the inner one.
    pub positions: Vec<[f32; 3]>,
    /// The unit normal at every corner, pointing up.
    pub normals: Vec<[f32; 3]>,
    /// The triangles, as indices into `positions`.
    pub triangles: Vec<[u32; 3]>,
}

/// Where the cells of the ground are and how they are cut into tiles, the same along x and z.
#[derive(Debug)]
struct Layout {
    /// The coordinate of cell line 0, in m.
    origin: f64,
    /// The side of a cell, in m.
    cell: f64,
    /// The first and the end of the cell lines of the ground.
    lines: (i32, i32),
    /// How many cells a tile has along a side.
    per_tile: i32,
}

impl Layout {
    fn tile_range(&self) -> (i32, i32) {
        (
            self.lines.0.div_euclid(self.per_tile),
            (self.lines.1 - 1).div_euclid(self.per_tile),
        )
    }

    /// The first and last cell line of tile `t`; the last tile may be smaller.
    fn span(&self, t: i32) -> (i32, i32) {
        (
            (t * self.per_tile).max(self.lines.0),
            ((t + 1) * self.per_tile).min(self.lines.1),
        )
    }

    fn coordinate(&self, line: i32) -> f64 {
        self.origin + f64::from(line) * self.cell
    }

    /// The tiles along one axis that can be within reach of the coordinate `p`.
    fn candidates(&self, p: f64) -> RangeInclusive<i32> {
        let (first, last) = self.tile_range();
        let line = (p - self.origin) / self.cell;
        let reach = REACH / self.cell;
        let per_tile = f64::from(self.per_tile);
        let pick = |v: f64| clamp_to_i32(((v) / per_tile).floor(), first, last);
        pick(line - reach)..=pick(line + reach)
    }

    /// The distance from `p` to the tile `t` along one axis; 0 inside it.
    fn gap(&self, t: i32, p: f64) -> f64 {
        let (a, b) = self.span(t);
        (self.coordinate(a) - p)
            .max(p - self.coordinate(b))
            .max(0.0)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the value is clamped to the range of an i32 just before"
)]
fn clamp_to_i32(v: f64, lo: i32, hi: i32) -> i32 {
    v.clamp(f64::from(lo), f64::from(hi)) as i32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a normal's component and a height are within f32"
)]
fn narrow(v: f64) -> f32 {
    v as f32
}

/// The slope along one axis from the neighbours, one-sided where one is missing.
fn slope(minus: Option<f32>, centre: f32, plus: Option<f32>, cell: f64) -> f64 {
    let side = |h: Option<f32>| h.map_or((f64::from(centre), 0.0), |h| (f64::from(h), 1.0));
    let (low, low_count) = side(minus);
    let (high, high_count) = side(plus);
    let span = cell * (low_count + high_count);
    if span > 0.0 { (high - low) / span } else { 0.0 }
}

/// The tiles of a ground, handed out once each as a path comes near.
#[derive(Debug)]
pub struct GroundTiles {
    layout: Layout,
    /// The heights; none for a flat ground, which is at 0 everywhere.
    grid: Option<HeightGrid>,
    issued: HashSet<TileId>,
}

impl GroundTiles {
    /// The tiles of `ground`.
    ///
    /// # Errors
    /// [`FormatError::Invalid`] when the ground breaks a rule of the format.
    pub fn new(ground: &Ground) -> Result<Self, FormatError> {
        let grid = heights(ground)?;
        let layout = match (&grid, ground) {
            (Some(grid), Ground::Bumpy { size, .. }) => {
                let cells = i32::try_from(grid.cells).unwrap_or(i32::MAX);
                // As many cells as make 2 m, with a tolerance so that 0.1 gives 20 and not 21.
                let wanted = (REACH / f64::from(grid.cell) - CELL_TOLERANCE)
                    .ceil()
                    .max(1.0);
                Layout {
                    origin: -f64::from(*size) / 2.0,
                    // Rapier spreads the grid over `size`, so the tiles do too.
                    cell: f64::from(*size) / f64::from(cells),
                    lines: (0, cells),
                    per_tile: clamp_to_i32(wanted, 1, cells),
                }
            }
            _ => Layout {
                origin: 0.0,
                cell: 1.0,
                lines: (-FLAT_LIMIT, FLAT_LIMIT),
                per_tile: 2,
            },
        };
        Ok(Self {
            layout,
            grid,
            issued: HashSet::new(),
        })
    }

    /// The tiles within 2 m of (x, z) that were not returned before.
    pub fn near(&mut self, x: f32, z: f32) -> Vec<Tile> {
        if !(x.is_finite() && z.is_finite()) {
            return Vec::new();
        }
        let (x, z) = (f64::from(x), f64::from(z));
        let mut found = Vec::new();
        for tx in self.layout.candidates(x) {
            for tz in self.layout.candidates(z) {
                let id = TileId { x: tx, z: tz };
                let gap = self.layout.gap(tx, x).hypot(self.layout.gap(tz, z));
                if gap < REACH && self.issued.insert(id) {
                    found.push(self.build(id));
                }
            }
        }
        found
    }

    fn height(&self, x: i32, z: i32) -> Option<f32> {
        match &self.grid {
            None => Some(0.0),
            Some(grid) => grid.at(usize::try_from(x).ok()?, usize::try_from(z).ok()?),
        }
    }

    /// The unit normal at a cell line: central differences, one-sided at the edge of the ground.
    fn normal(&self, x: i32, z: i32) -> [f32; 3] {
        let centre = self.height(x, z).unwrap_or(0.0);
        let cell = self.layout.cell;
        let along_x = slope(self.height(x - 1, z), centre, self.height(x + 1, z), cell);
        let along_z = slope(self.height(x, z - 1), centre, self.height(x, z + 1), cell);
        let length = (along_x * along_x + along_z * along_z + 1.0).sqrt();
        [
            narrow(-along_x / length),
            narrow(1.0 / length),
            narrow(-along_z / length),
        ]
    }

    fn build(&self, id: TileId) -> Tile {
        let (x_first, x_last) = self.layout.span(id.x);
        let (z_first, z_last) = self.layout.span(id.z);
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        for z in z_first..=z_last {
            for x in x_first..=x_last {
                let height = self.height(x, z).unwrap_or(0.0);
                positions.push([
                    narrow(self.layout.coordinate(x)),
                    height,
                    narrow(self.layout.coordinate(z)),
                ]);
                normals.push(self.normal(x, z));
            }
        }
        let cells_x = u32::try_from(x_last - x_first).unwrap_or(0);
        let cells_z = u32::try_from(z_last - z_first).unwrap_or(0);
        let width = cells_x + 1;
        let mut triangles = Vec::new();
        for row in 0..cells_z {
            for column in 0..cells_x {
                let p00 = row * width + column;
                let p10 = p00 + width;
                let p01 = p00 + 1;
                triangles.push([p00, p10, p01]);
                triangles.push([p10, p10 + 1, p01]);
            }
        }
        Tile {
            id,
            positions,
            normals,
            triangles,
        }
    }
}

#[cfg(test)]
mod tests;
