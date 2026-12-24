//! The rules of an episode that the writer and the reader share.

use std::collections::HashSet;

use super::records::{ContactOther, End, Header, Step};
use crate::checks::Checks;
use crate::error::{FormatError, Problem};
use crate::{body, scene};

impl Header {
    /// Checks the rules of §6.4 on the header and reports every broken one; paths are relative to
    /// the header, such as `body.parts[0].mass` or `clips[1].sha256`. The writer and the reader
    /// put `header.` in front.
    ///
    /// Body, scene, physics and conditions are checked by their own rules, so a float that is not
    /// finite is refused anywhere but in `start`.
    ///
    /// # Errors
    /// [`FormatError::Invalid`] with one problem per broken rule.
    pub fn validate(&self) -> Result<(), FormatError> {
        let mut checks = Checks::new();
        checks.nested("body", body::validate(&self.body));
        checks.nested("scene", scene::validate(&self.scene));
        checks.nested("scene", scene::check_with_body(&self.scene, &self.body));
        let clips = self.scene.clips.as_ref().map_or(0, Vec::len);
        checks.require(
            self.clips.len() == clips,
            "clips",
            "must have one hash for each clip of the scene",
        );
        for (index, clip) in self.clips.iter().enumerate() {
            checks.sha256(format_args!("clips[{index}].sha256"), &clip.sha256);
        }
        checks.not_empty("controller", &self.controller);
        if let Some(conditions) = &self.conditions {
            conditions.check(&mut checks, "conditions");
        }
        checks.nested("physics", self.physics.validate());
        checks.commit("commit", &self.commit);
        let mut seen = HashSet::new();
        for (index, name) in self.rewards.iter().enumerate() {
            let at = format_args!("rewards[{index}]");
            checks.not_empty(at, name);
            if !name.is_empty() {
                checks.require(
                    seen.insert(name.as_str()),
                    at,
                    "must be unique within its list",
                );
            }
        }
        checks.require(
            self.start.len() == self.body.parts.len(),
            "start",
            "must have one state for each part of the body",
        );
        checks.finish()
    }
}

/// [`Header::validate`] with `header` in front of every path, as the stream names it.
pub(super) fn validate_header(header: &Header) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    checks.nested("header", header.validate());
    checks.finish()
}

/// The lengths a step must have, taken from the header.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shape {
    parts: usize,
    targets: usize,
    rewards: usize,
}

impl Shape {
    pub(super) fn of(header: &Header) -> Self {
        Self {
            parts: header.body.parts.len(),
            targets: header.body.axis_count(),
            rewards: header.rewards.len(),
        }
    }
}

/// Checks that `step` is the step number `index` and fits the header. Paths are `step[index]`
/// followed by the path inside the step.
pub(super) fn check_step(shape: Shape, step: &Step, index: u32) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    let at = format_args!("step[{index}]");
    checks.require(
        step.step == index,
        format_args!("{at}.step"),
        "must be the number of the step before it plus 1, the first being 0",
    );
    checks.require(
        step.parts.len() == shape.parts,
        format_args!("{at}.parts"),
        "must have one state for each part of the body",
    );
    checks.require(
        step.targets.len() == shape.targets,
        format_args!("{at}.targets"),
        "must have one target for each axis of the body",
    );
    checks.require(
        step.rewards.len() == shape.rewards,
        format_args!("{at}.rewards"),
        "must have one number for each reward of the header",
    );
    for (i, contact) in step.contacts.iter().enumerate() {
        let exists = |part: u32| usize::try_from(part).is_ok_and(|p| p < shape.parts);
        checks.require(
            exists(contact.part),
            format_args!("{at}.contacts[{i}].part"),
            "must be a part of the body",
        );
        if let ContactOther::Part(other) = contact.other {
            checks.require(
                exists(other),
                format_args!("{at}.contacts[{i}].other"),
                "must be a part of the body",
            );
        }
    }
    checks.finish()
}

/// Checks that `end` counts the `steps` the stream held.
pub(super) fn check_end(end: End, steps: u32) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    checks.require(
        end.steps == steps,
        "end.steps",
        "must be the number of steps in the stream",
    );
    checks.finish()
}

/// The error for a stream that holds more steps than a counter of 32 bits can number.
pub(super) fn too_many_steps() -> FormatError {
    FormatError::Invalid(vec![Problem {
        path: "step".to_owned(),
        message: "must not be the 2^32th step or later".to_owned(),
    }])
}
