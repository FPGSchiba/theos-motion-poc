//! What drives a doll during one step (§6.3): motor targets, the helper and pushes.

use motion_formats::body::Body;
use motion_formats::episode::{HelperWrench, Target};
use rapier3d::prelude::PhysicsWorld;

use crate::convert::vector;
use crate::doll::{Doll, PairFilter};
use crate::error::SimError;

/// The wrench of no helper: zero force and zero torque. A scene without a helper has it in every
/// step.
pub const NO_HELPER: HelperWrench = HelperWrench {
    force: [0.0; 3],
    torque: [0.0; 3],
};

/// The target of an axis in the rest pose.
const REST: Target = Target {
    angle: 0.0,
    velocity: 0.0,
};

/// Everything that acts on a body during one step, besides gravity and contacts.
#[derive(Debug, Clone, PartialEq)]
pub struct Controls {
    /// The motor targets, one per axis in the order of the axis list of the body.
    pub targets: Vec<Target>,
    /// The force and torque on the pelvis; zeros without a helper.
    pub helper: HelperWrench,
    /// The pushes. Several on one part add up.
    pub pushes: Vec<Push>,
}

/// A force on the centre of a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Push {
    /// The index of the part, in body order.
    pub part: usize,
    /// The force in N, in world axes.
    pub force: [f32; 3],
}

impl Controls {
    /// The controls that hold the rest pose: all targets 0, no helper and no pushes.
    #[must_use]
    pub fn rest(body: &Body) -> Self {
        Self {
            targets: vec![REST; body.axis_count()],
            helper: NO_HELPER,
            pushes: Vec::new(),
        }
    }

    /// Sets these controls back to [`Controls::rest`] for a body of `axes` motor axes, keeping
    /// the memory of the buffers.
    pub(crate) fn reset_to_rest(&mut self, axes: usize) {
        self.targets.clear();
        self.targets.resize(axes, REST);
        self.helper = NO_HELPER;
        self.pushes.clear();
    }

    /// Checks the controls against a body with so many parts and motor axes.
    pub(crate) fn check(&self, parts: usize, axes: usize) -> Result<(), SimError> {
        if self.targets.len() != axes {
            return Err(SimError::TargetCount {
                expected: axes,
                found: self.targets.len(),
            });
        }
        let targets = self.targets.iter().flat_map(|t| [t.angle, t.velocity]);
        finite("targets", targets)?;
        let helper = [self.helper.force, self.helper.torque];
        finite("helper", helper.into_iter().flatten())?;
        if let Some(push) = self.pushes.iter().find(|push| push.part >= parts) {
            return Err(SimError::PushPart {
                part: push.part,
                parts,
            });
        }
        finite("pushes", self.pushes.iter().flat_map(|p| p.force))
    }
}

fn finite(what: &'static str, mut numbers: impl Iterator<Item = f32>) -> Result<(), SimError> {
    if numbers.all(f32::is_finite) {
        Ok(())
    } else {
        Err(SimError::ControlNotFinite { what })
    }
}

/// Steps the world once, with every doll driven by its controls. Helper and pushes act during this
/// step only; the motors keep their targets.
///
/// The controls are not checked here: see [`Controls::check`].
pub(crate) fn step_dolls(
    world: &mut PhysicsWorld,
    filter: &PairFilter,
    dolls: &[(&Doll, &Controls)],
) {
    for (doll, controls) in dolls {
        doll.set_targets(world, &controls.targets);
        add_forces(world, doll, controls);
    }
    world.step_with_events(filter, &());
    for (doll, _) in dolls {
        remove_forces(world, doll);
    }
}

/// Puts the helper on the pelvis and every push on its part. Parts never sleep, so there is nothing
/// to wake up.
fn add_forces(world: &mut PhysicsWorld, doll: &Doll, controls: &Controls) {
    if let Some(pelvis) = world.bodies.get_mut(doll.pelvis()) {
        pelvis.add_force(vector(controls.helper.force), false);
        pelvis.add_torque(vector(controls.helper.torque), false);
    }
    for push in &controls.pushes {
        let part = doll.parts().get(push.part);
        if let Some(part) = part.and_then(|&part| world.bodies.get_mut(part)) {
            part.add_force(vector(push.force), false);
        }
    }
}

/// Rapier keeps a force until it is taken off.
fn remove_forces(world: &mut PhysicsWorld, doll: &Doll) {
    for &part in doll.parts() {
        if let Some(part) = world.bodies.get_mut(part) {
            part.reset_forces(false);
            part.reset_torques(false);
        }
    }
}
