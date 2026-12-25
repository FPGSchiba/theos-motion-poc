//! The limb of a striker: the chain of parts from its tip up to the chest or the pelvis, and what
//! it does in one step.

use glam::DVec3;
use motion_formats::body::Body;
use motion_formats::episode::Step;

use super::is_trunk;
use crate::geometry::{Anchor, carried, single, vec3};

/// The parts of a limb, by their places in the body.
pub(super) struct Limb {
    tip: usize,
    pelvis: usize,
    /// The place and the mass in kg of every part, from the tip up.
    parts: Vec<(usize, f64)>,
    /// The joint between the limb and the chest or pelvis, carried by the limb's uppermost part.
    shoulder: Anchor,
}

/// A step in which a limb extends, in the numbers of the report.
pub(super) struct Extension {
    /// The velocity of the tip relative to the pelvis, in m/s.
    pub relative_velocity: [f32; 3],
    /// The unit vector from the shoulder to the tip.
    pub direction: [f32; 3],
    /// The length of `relative_velocity`.
    pub speed: f64,
}

impl Limb {
    /// The limb of the part at `tip` in a valid body; none when the tip is the chest or the pelvis
    /// itself.
    pub fn of(body: &Body, tip: usize) -> Option<Self> {
        if is_trunk(&body.parts[tip]) {
            return None;
        }
        let mut parts = Vec::new();
        let mut place = tip;
        loop {
            let part = &body.parts[place];
            parts.push((place, f64::from(part.mass)));
            let joint = body.parent_joint(&part.name)?;
            let parent = body.part_index(&joint.parent)?;
            if is_trunk(&body.parts[parent]) {
                return Some(Self {
                    tip,
                    pelvis: body.pelvis()?,
                    parts,
                    shoulder: Anchor::of(body, joint)?,
                });
            }
            place = parent;
        }
    }

    /// What the limb does in `step`; none when it does not extend or its tip is at the shoulder.
    ///
    /// Judged are the rounded numbers of the report in `f64`, as `strike::validate` does, so that
    /// a strike found here is never refused there.
    pub fn extension(&self, step: &Step) -> Option<Extension> {
        let tip = &step.parts[self.tip];
        let shoulder = carried(&step.parts[self.shoulder.child], self.shoulder.local);
        let direction = single((vec3(&tip.position) - shoulder).try_normalize()?);
        let pelvis = &step.parts[self.pelvis];
        let relative_velocity = single(vec3(&tip.velocity) - vec3(&pelvis.velocity));
        let velocity = vec3(&relative_velocity);
        (velocity.dot(vec3(&direction)) > 0.0).then(|| Extension {
            relative_velocity,
            direction,
            speed: velocity.length(),
        })
    }

    /// The velocity of the tip in the world, in m/s.
    pub fn tip_velocity(&self, step: &Step) -> [f32; 3] {
        step.parts[self.tip].velocity
    }

    /// The momentum of the limb in `now` minus that in `before`, in kg·m/s.
    pub fn momentum_change(&self, before: &Step, now: &Step) -> [f32; 3] {
        single(self.momentum(now) - self.momentum(before))
    }

    fn momentum(&self, step: &Step) -> DVec3 {
        self.parts
            .iter()
            .map(|&(place, mass)| vec3(&step.parts[place].velocity) * mass)
            .sum()
    }
}
