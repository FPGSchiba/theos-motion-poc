//! One body in one scene, stepped by its caller (§6.3).

use motion_formats::body::{self, Body};
use motion_formats::episode::{PartState, Step};
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{self, Scene};
use rapier3d::prelude::{ColliderHandle, PhysicsWorld};

use crate::controls::{Controls, NO_HELPER, step_dolls};
use crate::doll::{Doll, PairFilter};
use crate::error::SimError;
use crate::{contacts, ground, settings, start};

/// A doll in a scene.
///
/// A new episode needs a new world: there is no reset, since Rapier keeps traces of what ran before
/// (its issue #1053).
///
/// The world plays no clips and does not end at `scene.steps`; both are the caller's part.
pub struct World {
    physics: PhysicsWorld,
    filter: PairFilter,
    doll: Doll,
    ground: ColliderHandle,
    body: Body,
    settings: PhysicsSettings,
    start: Vec<PartState>,
    steps_done: u32,
}

impl World {
    /// Puts the body into the scene.
    ///
    /// With the pose `Rest` the start follows from the scene, and `start` must be `None`. With
    /// `Clip` it holds the state of every part in body order, already placed in the scene: turned
    /// by the yaw, moved so that the pelvis is above the position, and raised by `height` on bumpy
    /// ground. That is the caller's job; the world moves nothing.
    ///
    /// Shoves and the helper of the scene are not applied, and a warning is logged for each of the
    /// two: the caller turns them into [`Controls`].
    ///
    /// To replay an episode, pass `None` for a scene with `Rest` and the `start` of its header for
    /// one with `Clip`. In both cases [`World::start`] can then be compared with that header.
    ///
    /// # Errors
    /// [`SimError::Format`] when settings, body or scene are invalid or do not fit together,
    /// [`SimError::Settings`] for settings this build cannot run. For a wrong `start`:
    /// [`SimError::StartMissing`], [`SimError::StartNotWanted`], [`SimError::StateCount`],
    /// [`SimError::StartNotFinite`] and [`SimError::StartRotation`].
    pub fn new(
        body: &Body,
        scene: &Scene,
        settings: &PhysicsSettings,
        start: Option<&[PartState]>,
    ) -> Result<Self, SimError> {
        let mut physics = settings::physics_world(settings)?;
        body::validate(body)?;
        scene::validate(scene)?;
        scene::check_with_body(scene, body)?;
        let start = start::states(body, scene, start)?;
        let ground = ground::insert(&mut physics, &scene.ground)?;
        let mut filter = PairFilter::default();
        let doll = Doll::insert(&mut physics, &mut filter, body, &start)?;
        warn_of_ignored(scene);
        Ok(Self {
            physics,
            filter,
            doll,
            ground,
            body: body.clone(),
            settings: settings.clone(),
            start,
            steps_done: 0,
        })
    }

    /// The state of every part before step 0, in body order, for the header of an episode.
    #[must_use]
    pub fn start(&self) -> &[PartState] {
        &self.start
    }

    /// The body as simulated.
    #[must_use]
    pub fn body(&self) -> &Body {
        &self.body
    }

    /// The physics settings the world runs with.
    #[must_use]
    pub fn settings(&self) -> &PhysicsSettings {
        &self.settings
    }

    /// How many steps were done; also the number of the next step.
    #[must_use]
    pub fn steps_done(&self) -> u32 {
        self.steps_done
    }

    /// Writes the state of every part now into `out`, in body order; what was in `out` is dropped.
    /// Before step 0 these are the states of [`World::start`], and after a step those it reported.
    ///
    /// With this, a controller can answer to where the body is. See [`Doll::states`] for a part
    /// that went non-finite.
    pub fn states(&self, out: &mut Vec<PartState>) {
        self.doll.states(&self.physics, out);
    }

    /// The largest joint gap now, in m. See [`Doll::max_joint_gap`].
    #[must_use]
    pub fn max_joint_gap(&self) -> f32 {
        self.doll.max_joint_gap(&self.physics)
    }

    /// Steps the world once and writes what happened into `step`, whatever it held before.
    ///
    /// Helper and pushes act during this step only. `rewards` is left empty: the caller adds its
    /// own. The buffers of `step` are used again, so pass the same one every time (see
    /// [`empty_step`]).
    ///
    /// A simulation that breaks is no error: `step` holds what came out, and the caller ends the
    /// episode. When one part goes non-finite, usually all parts of the doll are NaN at once. But a
    /// part can also take absurd values that are finite, without any NaN, so the caller needs
    /// limits of its own as well.
    ///
    /// # Errors
    /// [`SimError::TargetCount`], [`SimError::PushPart`] and [`SimError::ControlNotFinite`] for
    /// wrong controls. Neither the world nor `step` has changed then.
    pub fn step(&mut self, controls: &Controls, step: &mut Step) -> Result<(), SimError> {
        controls.check(self.body.parts.len(), self.body.axis_count())?;
        step_dolls(&mut self.physics, &self.filter, &[(&self.doll, controls)]);
        step.step = self.steps_done;
        self.steps_done += 1;
        self.record(controls, step);
        Ok(())
    }

    /// Writes the state after a step, and the controls that led to it, into `step`.
    fn record(&self, controls: &Controls, step: &mut Step) {
        self.states(&mut step.parts);
        step.targets.clone_from(&controls.targets);
        step.helper = controls.helper;
        let parts = self.doll.colliders();
        contacts::read(&self.physics, parts, self.ground, &mut step.contacts);
        step.rewards.clear();
    }
}

/// Logs what the scene asks for and the world does not do by itself.
fn warn_of_ignored(scene: &Scene) {
    let shoves = scene.shoves.as_ref().map_or(0, Vec::len);
    if shoves > 0 {
        tracing::warn!(
            scene = scene.name,
            shoves,
            "the world does not apply the shoves of a scene"
        );
    }
    if scene.helper.is_some() {
        tracing::warn!(
            scene = scene.name,
            "the world does not apply the helper of a scene"
        );
    }
}

/// An empty buffer for [`World::step`].
#[must_use]
pub fn empty_step() -> Step {
    Step {
        step: 0,
        parts: Vec::new(),
        targets: Vec::new(),
        helper: NO_HELPER,
        contacts: Vec::new(),
        rewards: Vec::new(),
    }
}
