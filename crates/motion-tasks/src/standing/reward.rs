//! The reward terms of the standing task (spec §5.5): one function per term, one line in
//! [`TERMS`].

use glam::{Quat, Vec3};
use motion_formats::episode::PartState;

use super::settings::Weights;

/// What a reward term reads: the state after a step and the targets around it.
#[derive(Clone, Copy, Debug)]
pub struct State<'a> {
    /// The state of every part, in body order.
    pub parts: &'a [PartState],
    /// The place of the pelvis in `parts`.
    pub pelvis: usize,
    /// The place of the chest in `parts`.
    pub chest: usize,
    /// The angle of every motor axis, in rad.
    pub angles: &'a [f32],
    /// The targets the policy gave in this step, in rad.
    pub action: &'a [f32],
    /// The targets it gave in the step before; 0 in the first step of an episode.
    pub last_action: &'a [f32],
    /// Whether this step ends the episode inside the task.
    pub terminated: bool,
    /// The height of the pelvis in the rest pose, in m.
    pub rest_height: f32,
}

/// A reward term: its value in one step, before the weight.
pub type Term = fn(&State<'_>) -> f64;

/// The terms, by name, in the order of the rewards.
pub const TERMS: &[(&str, Term)] = &[
    ("alive", alive),
    ("upright", upright),
    ("height", height),
    ("still", still),
    ("pose", pose),
    ("action_rate", action_rate),
    ("fall", fall),
];

/// The weights of `w`, in the order of [`TERMS`].
#[must_use]
pub fn weights(w: &Weights) -> [f64; 7] {
    [
        w.alive,
        w.upright,
        w.height,
        w.still,
        w.pose,
        w.action_rate,
        w.fall,
    ]
}

/// Writes `weight × value` of every term into `out`, in the order of [`TERMS`].
pub fn write(state: &State<'_>, weights: &[f64], out: &mut [f32]) {
    for ((slot, (_, term)), weight) in out.iter_mut().zip(TERMS).zip(weights) {
        #[expect(clippy::cast_possible_truncation, reason = "rewards are f32")]
        let reward = (weight * term(state)) as f32;
        *slot = reward;
    }
}

fn squares(values: impl Iterator<Item = f32>) -> f64 {
    values.map(|v| f64::from(v) * f64::from(v)).sum()
}

/// 1 in every step.
fn alive(_: &State<'_>) -> f64 {
    1.0
}

/// `-(1 - cos θ)`, θ the tilt of the chest from vertical: `cos θ` is the world `y` of the chest's
/// local `y` axis.
fn upright(state: &State<'_>) -> f64 {
    let chest = Quat::from_array(state.parts[state.chest].rotation);
    let up = chest * Vec3::Y;
    -(1.0 - f64::from(up.y))
}

/// `-|h - h_rest|` of the pelvis.
fn height(state: &State<'_>) -> f64 {
    let h = f64::from(state.parts[state.pelvis].position[1]);
    -(h - f64::from(state.rest_height)).abs()
}

/// `-|v_xz|²` of the pelvis.
fn still(state: &State<'_>) -> f64 {
    let [x, _, z] = state.parts[state.pelvis].velocity;
    -squares([x, z].into_iter())
}

/// `-Σ angle²` over all axes.
fn pose(state: &State<'_>) -> f64 {
    -squares(state.angles.iter().copied())
}

/// `-Σ (a_t - a_{t-1})²` over the targets.
fn action_rate(state: &State<'_>) -> f64 {
    let changes = state
        .action
        .iter()
        .zip(state.last_action)
        .map(|(a, b)| a - b);
    -squares(changes)
}

/// `-1` in the step that terminates the episode, else 0.
fn fall(state: &State<'_>) -> f64 {
    if state.terminated { -1.0 } else { 0.0 }
}
