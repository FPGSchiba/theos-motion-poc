//! One setting of the helper that the sweep tries.

use std::collections::BTreeMap;

use motion_formats::conditions::ConditionValue;
use motion_formats::scene::HelperSettings;

use crate::stage::Stage;

/// The six numbers of the helper that a sweep changes; the other springs come from the scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    /// The height the hips are held at, in m.
    pub hip_height: f64,
    /// The stiffness of the lift, in N/m.
    pub stiffness: f64,
    /// The damping of the lift, in N·s/m.
    pub damping: f64,
    /// The most force it lifts with, in N.
    pub max_up_force: f64,
    /// The most force it pushes sideways with, in N.
    pub max_side_force: f64,
    /// The most torque it keeps the body upright with, in N·m.
    pub max_upright_torque: f64,
}

impl Setting {
    /// The helper of a scene with this setting; its other springs stay as the scene has them.
    ///
    /// A value too big for `f32` becomes the biggest one; [`Plan::parse`](super::Plan::parse)
    /// refuses such values, so this only shows for a setting made by hand.
    #[must_use]
    pub fn helper(&self, scene: &HelperSettings) -> HelperSettings {
        HelperSettings {
            hip_height: narrow(self.hip_height),
            stiffness: narrow(self.stiffness),
            damping: narrow(self.damping),
            max_up_force: narrow(self.max_up_force),
            max_side_force: narrow(self.max_side_force),
            max_upright_torque: narrow(self.max_upright_torque),
            ..*scene
        }
    }

    /// `stage` with the helper of its scene at this setting; one without a helper stays as it is.
    pub(super) fn applied_to(&self, stage: &Stage) -> Stage {
        let mut changed = stage.clone();
        changed.scene.helper = stage.scene.helper.map(|helper| self.helper(&helper));
        changed
    }

    /// The five settings of a point of the sweep, as conditions of its values. The damping is not
    /// one: it is the stiffness times a ratio of the plan.
    #[must_use]
    pub fn conditions(&self) -> BTreeMap<String, ConditionValue> {
        [
            ("hip_height", self.hip_height),
            ("stiffness", self.stiffness),
            ("max_up_force", self.max_up_force),
            ("max_side_force", self.max_side_force),
            ("max_upright_torque", self.max_upright_torque),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), ConditionValue::Number(value)))
        .collect()
    }
}

/// An `f64` of the plan as the `f32` of a scene file; never infinite.
#[expect(
    clippy::cast_possible_truncation,
    reason = "f32 is the precision of a scene file; the value is clamped into its range first"
)]
fn narrow(x: f64) -> f32 {
    x.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32
}
