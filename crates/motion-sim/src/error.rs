//! The errors of the simulation.

use motion_formats::FormatError;

/// Why the simulation refused something.
#[derive(Debug, thiserror::Error)]
pub enum SimError {
    /// A body, scene, ground or settings value is invalid.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The settings ask for something this build cannot run; the keys are named.
    #[error("this build cannot run the settings: {}", .keys.join(", "))]
    Settings {
        /// The keys of the settings, such as `rapier_version`.
        keys: Vec<&'static str>,
    },
    /// There is not one state per part of the body.
    #[error("got {found} part states for a body with {expected} parts")]
    StateCount {
        /// The parts of the body.
        expected: usize,
        /// The states given.
        found: usize,
    },
    /// The scene starts in the pose `Clip`, and no part states were given.
    #[error("a scene that starts in the pose of a clip needs the state of every part")]
    StartMissing,
    /// The scene starts in the pose `Rest`, and part states were given.
    #[error("a scene that starts in the rest pose takes no part states")]
    StartNotWanted,
    /// A number in the start state of a part is not finite.
    #[error("the start state of part {part} is not finite")]
    StartNotFinite {
        /// The index of the part, in body order.
        part: usize,
    },
    /// The start rotation of a part does not have length 1.
    #[error("the start rotation of part {part} does not have length 1")]
    StartRotation {
        /// The index of the part, in body order.
        part: usize,
    },
    /// There is not one target per motor axis of the body.
    #[error("got {found} targets for a body with {expected} motor axes")]
    TargetCount {
        /// The motor axes of the body.
        expected: usize,
        /// The targets given.
        found: usize,
    },
    /// A push names a part the body does not have.
    #[error("a push on part {part} of a body with {parts} parts, counted from 0")]
    PushPart {
        /// The index in the push.
        part: usize,
        /// The parts of the body.
        parts: usize,
    },
    /// A number in the controls of a step is not finite.
    #[error("the {what} of the controls are not finite")]
    ControlNotFinite {
        /// The field of the controls: `targets`, `helper` or `pushes`.
        what: &'static str,
    },
    /// A bench plan that cannot be run.
    #[error("the bench plan is refused: {reason}")]
    BenchPlan {
        /// What is wrong with it.
        reason: &'static str,
    },
}
