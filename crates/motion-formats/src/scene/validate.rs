//! The rules of a scene that a parser cannot see, apart from the body.

use super::{HelperSettings, Hold, Pose, Scene, SceneClip, Shove};
use crate::checks::Checks;
use crate::error::FormatError;
use crate::ground;

/// Checks every rule of §6.6 that needs no body and reports every broken one. The files the scene
/// names are not opened.
///
/// # Errors
/// [`FormatError::Invalid`] with one problem per broken rule.
pub fn validate(scene: &Scene) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    checks.not_empty("name", &scene.name);
    checks.relative_path("body", &scene.body);
    checks.require(scene.steps > 0, "steps", "must be above 0");
    ground::check(&mut checks, &scene.ground);
    checks.finite("start.position", &scene.start.position);
    checks.finite("start.yaw", &[scene.start.yaw]);
    let clips = scene.clips.as_deref().unwrap_or_default();
    checks.require(
        scene.start.pose != Pose::Clip || !clips.is_empty(),
        "start.pose",
        "must not be Clip without a clip",
    );
    clip_rules(&mut checks, clips, scene.steps);
    for (index, shove) in scene.shoves.iter().flatten().enumerate() {
        shove_rules(&mut checks, index, shove, scene.steps);
    }
    if let Some(helper) = &scene.helper {
        helper_rules(&mut checks, helper);
    }
    checks.finish()
}

fn clip_rules(checks: &mut Checks, clips: &[SceneClip], steps: u32) {
    let mut previous: Option<u32> = None;
    for (index, clip) in clips.iter().enumerate() {
        let at = format_args!("clips[{index}]");
        checks.relative_path(format_args!("{at}.file"), &clip.file);
        let start = format_args!("{at}.start_step");
        match previous {
            None => checks.require(clip.start_step == 0, start, "must be 0 for the first clip"),
            Some(before) => checks.require(
                clip.start_step >= before,
                start,
                "must not be before the start of the clip before",
            ),
        }
        checks.require(
            steps == 0 || clip.start_step < steps,
            start,
            "must be before the end of the scene",
        );
        if let Some(from) = clip.from {
            checks.not_negative(format_args!("{at}.from"), from);
        }
        if let Some(hold) = clip.hold {
            hold_rules(checks, index, clip, hold);
        }
        previous = Some(clip.start_step);
    }
}

fn hold_rules(checks: &mut Checks, index: usize, clip: &SceneClip, hold: Hold) {
    let at = format!("clips[{index}].hold");
    checks.require(index > 0, &at, "must not be on the base clip");
    let key = format!("{at}.at");
    checks.finite(&key, &[hold.at]);
    checks.require(
        !hold.at.is_finite() || hold.at >= clip.from.unwrap_or(0.0).max(0.0),
        &key,
        "must not be before the start of the clip",
    );
    checks.require(
        hold.until_step >= clip.start_step,
        format!("{at}.until_step"),
        "must not be before the start of the clip",
    );
}

fn shove_rules(checks: &mut Checks, index: usize, shove: &Shove, steps: u32) {
    let at = format_args!("shoves[{index}]");
    checks.not_empty(format_args!("{at}.part"), &shove.part);
    checks.require(
        steps == 0 || shove.start_step < steps,
        format_args!("{at}.start_step"),
        "must be before the end of the scene",
    );
    checks.require(
        shove.steps > 0,
        format_args!("{at}.steps"),
        "must be above 0",
    );
    checks.finite(format_args!("{at}.force"), &shove.force);
}

fn helper_rules(checks: &mut Checks, helper: &HelperSettings) {
    let values = [
        ("hip_height", helper.hip_height),
        ("stiffness", helper.stiffness),
        ("damping", helper.damping),
        ("side_stiffness", helper.side_stiffness),
        ("side_damping", helper.side_damping),
        ("upright_stiffness", helper.upright_stiffness),
        ("upright_damping", helper.upright_damping),
        ("max_up_force", helper.max_up_force),
        ("max_side_force", helper.max_side_force),
        ("max_upright_torque", helper.max_upright_torque),
    ];
    for (key, value) in values {
        checks.not_negative(format_args!("helper.{key}"), value);
    }
}
