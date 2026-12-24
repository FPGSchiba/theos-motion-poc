//! Many dolls in one world, as in a game (§6.7): in a grid on bumpy ground, each pushed once.

use std::time::{Duration, Instant};

use motion_formats::body::Body;
use motion_formats::episode::PartState;
use motion_formats::ground::Ground;
use rapier3d::prelude::PhysicsWorld;

use super::GROUND_SEED;
use crate::controls::step_dolls;
use crate::doll::{Doll, PairFilter, pelvis_index, rest_states};
use crate::{Controls, Push, SimError, ground, settings};

/// The distance between two dolls of a row, and between two rows, in m.
const SPACING_M: f32 = 2.5;
/// The ground reaches this far beyond the outer dolls, in m.
const MARGIN_M: f32 = 10.0;
/// The ground is at least this wide, in m.
const MIN_SIZE_M: f32 = 40.0;
/// Every height of the ground is within this, in m.
const BUMP_HEIGHT_M: f32 = 0.05;
/// The side of one cell of the ground, in m.
const CELL_M: f32 = 0.25;
const FRICTION: f32 = 0.9;
/// The impulse of the push on each chest, in N·s.
const PUSH_IMPULSE_NS: f32 = 40.0;
/// The length of a step, in s.
const STEP_S: f32 = 1.0 / 60.0;
/// The push acts during the first step only, so its force is the impulse over that step, in N.
const PUSH_FORCE_N: f32 = PUSH_IMPULSE_NS / STEP_S;
/// The direction of the push on doll `k` is this angle times `k`, in rad.
const PUSH_TURN_RAD: f32 = 0.7;
/// The part that is pushed, and read to see that the doll fell.
const CHEST: &str = "chest";

/// Dolls of one body in one world, holding the rest pose.
pub(super) struct Crowd {
    physics: PhysicsWorld,
    filter: PairFilter,
    dolls: Vec<Doll>,
    /// What drives every doll in a step without a push.
    rest: Controls,
    /// What drives each doll in the first step, in the order of `dolls`.
    pushed: Vec<Controls>,
}

impl Crowd {
    /// `count` dolls of the body, each above its place in the grid, standing on bumpy ground.
    pub(super) fn new(body: &Body, count: u32) -> Result<Self, SimError> {
        let chest = body.part_index(CHEST).ok_or(SimError::BenchPlan {
            reason: "the body has no part named chest",
        })?;
        let pelvis = body.parts[pelvis_index(body)?].position;
        let mut physics = settings::physics_world(&settings::standard())?;
        ground::insert(&mut physics, &ground_for(count))?;
        let mut filter = PairFilter::default();
        let mut dolls = Vec::new();
        let mut pushed = Vec::new();
        for k in 0..count {
            let [x, z] = place(k, count);
            let states = shifted(&rest_states(body), pelvis, [x, z]);
            dolls.push(Doll::insert(&mut physics, &mut filter, body, &states)?);
            pushed.push(push(body, chest, k));
        }
        Ok(Self {
            physics,
            filter,
            dolls,
            rest: Controls::rest(body),
            pushed,
        })
    }

    /// Steps the world once with every doll driven as `World::step` drives it, with every chest
    /// pushed when `first`. Returns the time of the step alone.
    pub(super) fn step(&mut self, first: bool) -> Duration {
        let drive = |k: usize, doll| {
            let controls = if first { &self.pushed[k] } else { &self.rest };
            (doll, controls)
        };
        let driven: Vec<_> = self
            .dolls
            .iter()
            .enumerate()
            .map(|(k, d)| drive(k, d))
            .collect();
        let started = Instant::now();
        step_dolls(&mut self.physics, &self.filter, &driven);
        started.elapsed()
    }
}

/// The ground under `count` dolls.
fn ground_for(count: u32) -> Ground {
    let (columns, _) = grid(count);
    let reach = metres(columns.saturating_sub(1)) * SPACING_M + 2.0 * MARGIN_M;
    let size = (reach.max(MIN_SIZE_M) / CELL_M).ceil() * CELL_M;
    Ground::Bumpy {
        friction: FRICTION,
        height: BUMP_HEIGHT_M,
        cell: CELL_M,
        size,
        seed: GROUND_SEED,
    }
}

/// The columns and rows of the grid: `ceil(sqrt(count))` dolls to a row.
fn grid(count: u32) -> (u32, u32) {
    let root = count.isqrt();
    let columns = if root * root < count { root + 1 } else { root };
    (columns, count.div_ceil(columns.max(1)))
}

/// The place of doll `k` on the ground, `[x, z]` in m: the grid is centred on the origin.
fn place(k: u32, count: u32) -> [f32; 2] {
    let (columns, rows) = grid(count);
    let centred = |index: u32, of: u32| (metres(index) - 0.5 * metres(of - 1)) * SPACING_M;
    [centred(k % columns, columns), centred(k / columns, rows)]
}

/// The states with the pelvis moved above `[x, z]`, and raised so that no foot is in a bump.
fn shifted(states: &[PartState], pelvis: [f32; 3], [x, z]: [f32; 2]) -> Vec<PartState> {
    let shift = |state: &PartState| PartState {
        position: [
            x + state.position[0] - pelvis[0],
            state.position[1] + BUMP_HEIGHT_M,
            z + state.position[2] - pelvis[2],
        ],
        ..*state
    };
    states.iter().map(shift).collect()
}

/// The controls of the first step of doll `k`: rest, and the push on its chest.
fn push(body: &Body, chest: usize, k: u32) -> Controls {
    let angle = PUSH_TURN_RAD * metres(k);
    let mut controls = Controls::rest(body);
    controls.pushes.push(Push {
        part: chest,
        force: [PUSH_FORCE_N * angle.cos(), 0.0, PUSH_FORCE_N * angle.sin()],
    });
    controls
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a count of dolls is far below 2^24, and above it the ground is refused"
)]
fn metres(count: u32) -> f32 {
    count as f32
}

#[cfg(test)]
impl Crowd {
    /// The height of every chest of this body, in m; NaN for a part that is not there.
    pub(super) fn chest_heights(&self, body: &Body) -> Vec<f32> {
        let chest = body.part_index(CHEST);
        let height = |doll: &Doll| {
            let part = chest.and_then(|chest| self.physics.bodies.get(*doll.parts().get(chest)?));
            part.map_or(f32::NAN, |part| part.translation().y)
        };
        self.dolls.iter().map(height).collect()
    }

    /// The largest joint gap of every doll, in m.
    pub(super) fn joint_gaps(&self) -> Vec<f32> {
        let gap = |doll: &Doll| doll.max_joint_gap(&self.physics);
        self.dolls.iter().map(gap).collect()
    }
}
