//! The arrows: the helper's force and the contacts, to one scale (§6.2).

use motion_formats::body::Body;
use motion_formats::physics::PhysicsSettings;

use super::narrow;

/// The weight, in N, that one metre of arrow stands for when there is no gravity.
const WEIGHT_WITHOUT_GRAVITY: f64 = 1_000.0;
/// How far beside the pelvis the helper arrow starts, along world X, in m.
const HELPER_OFFSET: f64 = 0.4;

/// An arrow in the world: from `origin`, by `vector`, both in m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    /// Where it starts.
    pub origin: [f32; 3],
    /// Where it points and how long it is.
    pub vector: [f32; 3],
}

/// A value that is not finite, so that nothing of it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NotFinite;

/// The scale of the arrows: one metre for the weight of the body.
#[derive(Debug, Clone, Copy)]
pub(super) struct Scale {
    weight: f64,
    has_gravity: bool,
    steps_per_second: f64,
}

impl Scale {
    /// The sum of the masses times the length of gravity, or 1,000 N without gravity.
    pub(super) fn new(body: &Body, physics: &PhysicsSettings) -> Self {
        let mass: f64 = body.parts.iter().map(|part| f64::from(part.mass)).sum();
        let gravity = physics
            .gravity
            .iter()
            .map(|g| f64::from(*g).powi(2))
            .sum::<f64>()
            .sqrt();
        let has_gravity = gravity > 0.0;
        Self {
            weight: if has_gravity {
                mass * gravity
            } else {
                WEIGHT_WITHOUT_GRAVITY
            },
            has_gravity,
            steps_per_second: f64::from(physics.steps_per_second),
        }
    }

    /// The arrow of the helper force, from 0.4 m beside the pelvis; none for a force of 0.
    pub(super) fn helper(
        &self,
        pelvis: [f32; 3],
        force: [f32; 3],
    ) -> Result<Option<Arrow>, NotFinite> {
        let origin = [
            f64::from(pelvis[0]) + HELPER_OFFSET,
            f64::from(pelvis[1]),
            f64::from(pelvis[2]),
        ];
        let vector = force.map(|f| f64::from(f) / self.weight);
        if force.iter().all(|f| *f == 0.0) {
            return Ok(None);
        }
        finite_arrow(origin, vector).map(Some)
    }

    /// The arrow of a contact: along the normal, as long as impulse over the step in N, to the
    /// same scale.
    pub(super) fn contact(
        &self,
        point: [f32; 3],
        normal: [f32; 3],
        impulse: f32,
    ) -> Result<Arrow, NotFinite> {
        let scale = f64::from(impulse) * self.steps_per_second / self.weight;
        finite_arrow(point.map(f64::from), normal.map(|n| f64::from(n) * scale))
    }

    /// The upward part of the helper force over the weight; none without gravity.
    pub(super) fn helper_share(&self, force_y: f32) -> Option<Result<f64, NotFinite>> {
        if !self.has_gravity {
            return None;
        }
        let share = f64::from(force_y).max(0.0) / self.weight;
        Some(if force_y.is_finite() && share.is_finite() {
            Ok(share)
        } else {
            Err(NotFinite)
        })
    }
}

/// The arrow, when every number of it is finite as an `f32`.
fn finite_arrow(origin: [f64; 3], vector: [f64; 3]) -> Result<Arrow, NotFinite> {
    let origin = origin.map(narrow);
    let vector = vector.map(narrow);
    if origin.iter().chain(&vector).all(|v| v.is_finite()) {
        Ok(Arrow { origin, vector })
    } else {
        Err(NotFinite)
    }
}
