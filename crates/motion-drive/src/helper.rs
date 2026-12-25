//! The wrench of the helper (§5.3): a capped spring force on the centre of the pelvis.

use glam::DVec3;
use motion_clips::RootState;
use motion_clips::rotation::{array3, log, quat, vec3};
use motion_formats::episode::{HelperWrench, PartState};
use motion_formats::scene::HelperSettings;

/// The wrench of no helper.
pub(crate) const NONE: HelperWrench = HelperWrench {
    force: [0.0; 3],
    torque: [0.0; 3],
};

/// The wrench of §5.3, from the pelvis at the start of a step and the goal at the same time.
///
/// All the geometry is in `f64`, in world axes. The three limits are independent. Zeros when a
/// number of `pelvis` is not finite; the caller ends the episode.
#[must_use]
pub fn wrench(settings: &HelperSettings, goal: &RootState, pelvis: &PartState) -> HelperWrench {
    if !is_finite(pelvis) {
        return NONE;
    }
    let up = lift(settings, pelvis);
    let side = sideways(settings, goal, pelvis);
    let torque = upright(settings, goal, pelvis);
    HelperWrench {
        force: array3(side + DVec3::new(0.0, up, 0.0)),
        torque: array3(torque),
    }
}

/// Whether every number of the state is finite.
fn is_finite(state: &PartState) -> bool {
    state
        .position
        .iter()
        .chain(&state.velocity)
        .chain(&state.angular_velocity)
        .chain(&state.rotation)
        .all(|x| x.is_finite())
}

/// The upward force: it lifts to the hip height and never pulls down.
fn lift(settings: &HelperSettings, pelvis: &PartState) -> f64 {
    let y = f64::from(pelvis.position[1]);
    let v_y = f64::from(pelvis.velocity[1]);
    let force = f64::from(settings.stiffness) * (f64::from(settings.hip_height) - y)
        - f64::from(settings.damping) * v_y;
    force.max(0.0).min(f64::from(settings.max_up_force))
}

/// The horizontal force that pulls the pelvis along the goal.
fn sideways(settings: &HelperSettings, goal: &RootState, pelvis: &PartState) -> DVec3 {
    let dp = vec3(goal.position) - vec3(pelvis.position);
    let dv = vec3(goal.velocity) - vec3(pelvis.velocity);
    let force = f64::from(settings.side_stiffness) * dp + f64::from(settings.side_damping) * dv;
    clamp(
        DVec3::new(force.x, 0.0, force.z),
        f64::from(settings.max_side_force),
    )
}

/// The torque that turns the pelvis to the goal, in world axes.
fn upright(settings: &HelperSettings, goal: &RootState, pelvis: &PartState) -> DVec3 {
    let e = log(quat(goal.rotation) * quat(pelvis.rotation).inverse());
    let dw = vec3(goal.angular_velocity) - vec3(pelvis.angular_velocity);
    let torque =
        f64::from(settings.upright_stiffness) * e + f64::from(settings.upright_damping) * dw;
    clamp(torque, f64::from(settings.max_upright_torque))
}

/// Shortens `v` to `limit` and keeps its direction.
fn clamp(v: DVec3, limit: f64) -> DVec3 {
    let length = v.length();
    if length > limit {
        v * (limit / length)
    } else {
        v
    }
}
