//! The fall rule (spec §5.2): when a body counts as fallen.

use motion_formats::body::{Body, Role};
use motion_formats::episode::{ContactOther, Step};
use motion_formats::ground::{self, Ground, HeightGrid};
use motion_formats::{FormatError, Problem};

/// The rule that tells whether a step is a fall.
///
/// A step is a fall when the pelvis, the chest or the head touches the ground, or when the pelvis
/// is lower above the ground than half its height in the rest pose. Hands and knees on the
/// ground are no fall.
#[derive(Debug, Clone)]
pub struct FallRule {
    /// The parts with the role `Pelvis`, `Chest` or `Head`.
    trunk: Vec<u32>,
    pelvis: usize,
    /// Half the height of the pelvis in the rest pose, in m.
    limit: f64,
    terrain: Terrain,
}

impl FallRule {
    /// The rule for `body` on `ground`.
    ///
    /// # Errors
    /// [`FormatError::Invalid`] when the ground breaks a rule of the format, or when the body has
    /// no pelvis.
    pub fn new(body: &Body, ground: &Ground) -> Result<Self, FormatError> {
        let terrain = Terrain::new(ground)?;
        let pelvis = body.pelvis().ok_or_else(|| {
            FormatError::Invalid(vec![Problem {
                path: "body".to_owned(),
                message: "must have a part with the role Pelvis".to_owned(),
            }])
        })?;
        Ok(Self {
            trunk: trunk_parts(body),
            pelvis,
            limit: f64::from(body.parts[pelvis].position[1]) / 2.0,
            terrain,
        })
    }

    /// Whether `step` is a fall.
    #[must_use]
    pub fn is_fallen(&self, step: &Step) -> bool {
        let on_ground = step
            .contacts
            .iter()
            .any(|c| c.other == ContactOther::Ground && self.trunk.contains(&c.part));
        on_ground || self.pelvis_is_low(step)
    }

    fn pelvis_is_low(&self, step: &Step) -> bool {
        step.parts.get(self.pelvis).is_some_and(|pelvis| {
            let [x, y, z] = pelvis.position;
            f64::from(y) < self.terrain.height_at(x, z) + self.limit
        })
    }
}

fn trunk_parts(body: &Body) -> Vec<u32> {
    body.parts
        .iter()
        .enumerate()
        .filter(|(_, part)| {
            part.roles.as_ref().is_some_and(|roles| {
                roles
                    .iter()
                    .any(|r| matches!(r, Role::Pelvis | Role::Chest | Role::Head))
            })
        })
        .filter_map(|(index, _)| u32::try_from(index).ok())
        .collect()
}

/// The ground's height under a point: 0 on flat ground and outside the grid, interpolated
/// bilinearly inside a bumpy one.
#[derive(Debug, Clone)]
struct Terrain {
    grid: Option<Grid>,
}

#[derive(Debug, Clone)]
struct Grid {
    heights: HeightGrid,
    /// Half the side of the whole ground, in m.
    half: f64,
    /// The number of cells along a side, as a number.
    cells: f64,
}

impl Terrain {
    fn new(ground: &Ground) -> Result<Self, FormatError> {
        let grid = match (ground::heights(ground)?, ground) {
            (Some(heights), Ground::Bumpy { size, .. }) => {
                let cells = u32::try_from(heights.cells).map_or(f64::NAN, f64::from);
                Some(Grid {
                    half: f64::from(*size) / 2.0,
                    cells,
                    heights,
                })
            }
            _ => None,
        };
        Ok(Self { grid })
    }

    fn height_at(&self, x: f32, z: f32) -> f64 {
        self.grid
            .as_ref()
            .and_then(|grid| grid.height_at(f64::from(x), f64::from(z)))
            .unwrap_or(0.0)
    }
}

impl Grid {
    /// None outside the grid; the far edges belong to it.
    fn height_at(&self, x: f64, z: f64) -> Option<f64> {
        let (ix, fx) = self.locate(x)?;
        let (iz, fz) = self.locate(z)?;
        let corner = |dx: usize, dz: usize| self.heights.at(ix + dx, iz + dz).map(f64::from);
        Some(
            (1.0 - fx) * (1.0 - fz) * corner(0, 0)?
                + fx * (1.0 - fz) * corner(1, 0)?
                + (1.0 - fx) * fz * corner(0, 1)?
                + fx * fz * corner(1, 1)?,
        )
    }

    /// The cell along one axis and how far into it, from 0 to 1.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "`scaled` is between 0 and the number of cells, from 1 to 4096, checked just before"
    )]
    fn locate(&self, coordinate: f64) -> Option<(usize, f64)> {
        let cell = 2.0 * self.half / self.cells;
        let scaled = (coordinate + self.half) / cell;
        if !(0.0..=self.cells).contains(&scaled) {
            return None;
        }
        let index = (scaled.floor() as usize).min(self.heights.cells - 1);
        let whole = u32::try_from(index).map_or(f64::NAN, f64::from);
        Some((index, scaled - whole))
    }
}
