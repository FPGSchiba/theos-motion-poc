//! What the tests share: the two bodies, a world without gravity and readings of a doll.

use std::path::PathBuf;

use motion_formats::body::{self, Body};
use motion_formats::episode::PartState;
use motion_sim::doll::{Doll, PairFilter};
use motion_sim::settings;
use rapier3d::prelude::{PhysicsWorld, Rotation, Vector};

/// The human body, `bodies/human.body.ron`, loaded and validated.
pub fn human() -> Body {
    load(&["bodies", "human.body.ron"])
}

/// The example doll of the body contract, loaded and validated.
pub fn doll() -> Body {
    load(&["docs", "contracts", "examples", "doll.body.ron"])
}

/// Loads a body file by its path from the root of the workspace.
fn load(path: &[&str]) -> Body {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let path = path.iter().fold(root, |path, name| path.join(name));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    body::load(&text).unwrap_or_else(|e| panic!("{} does not load: {e}", path.display()))
}

/// An empty world with the standard settings but no gravity.
pub fn weightless() -> PhysicsWorld {
    let mut settings = settings::standard();
    settings.gravity = [0.0; 3];
    settings::physics_world(&settings).expect("valid settings")
}

/// Puts the body into the world with the given states.
pub fn insert(
    world: &mut PhysicsWorld,
    filter: &mut PairFilter,
    body: &Body,
    states: &[PartState],
) -> Doll {
    Doll::insert(world, filter, body, states).expect("a valid body and its states")
}

/// Steps the world `steps` times.
pub fn run(world: &mut PhysicsWorld, filter: &PairFilter, steps: usize) {
    for _ in 0..steps {
        world.step_with_events(filter, &());
    }
}

/// The states of all parts of the doll.
pub fn states(doll: &Doll, world: &PhysicsWorld) -> Vec<PartState> {
    let mut out = Vec::new();
    doll.states(world, &mut out);
    out
}

/// The place of a part in the body.
pub fn part_index(body: &Body, name: &str) -> usize {
    body.part_index(name)
        .unwrap_or_else(|| panic!("no part {name}"))
}

/// The place of a joint in the body.
pub fn joint_index(body: &Body, name: &str) -> usize {
    body.joints
        .iter()
        .position(|j| j.name == name)
        .unwrap_or_else(|| panic!("no joint {name}"))
}

/// The rotation of a joint, inverse(parent) · child.
pub fn joint_rotation(body: &Body, states: &[PartState], joint: usize) -> [f32; 4] {
    let joint = &body.joints[joint];
    let of = |name: &str| Rotation::from_array(states[part_index(body, name)].rotation);
    (of(&joint.parent).inverse() * of(&joint.child)).to_array()
}

/// A generator of directions with a fixed seed, so that a test pushes the same way every run.
pub struct Directions(u64);

impl Directions {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    /// The next number in `[-1, 1)`, from a xorshift generator.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        // 24 bits fit a f32 exactly.
        let bits = u32::try_from(self.0 >> 40).unwrap_or(0);
        f32::from_bits(0x3f80_0000 | (bits & 0x007f_ffff)) * 2.0 - 3.0
    }

    /// A random direction, as a vector of length 1.
    pub fn next_unit(&mut self) -> Vector {
        loop {
            let v = Vector::new(self.next(), self.next(), self.next());
            // The corners of the cube would favour the diagonals; the rest is even.
            if (1e-3..=1.0).contains(&v.length_squared()) {
                return v.normalize();
            }
        }
    }
}
