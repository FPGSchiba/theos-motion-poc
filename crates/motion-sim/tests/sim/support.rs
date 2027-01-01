//! What the tests share: the two bodies, scenes and worlds, and readings of dolls and steps.

use std::path::PathBuf;

use motion_formats::body::{self, Body, Shape};
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::{ClipHash, Header, PartState, Step};
use motion_formats::ground::Ground;
use motion_formats::scene::{Pose, Scene, SceneClip, Start};
use motion_sim::doll::{Doll, PairFilter, rest_states};
use motion_sim::{SimError, World, settings};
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
    /// A generator that starts from `seed`; a seed of 0 would stay 0, so it counts as 1.
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    /// The next number in `[-1, 1)`, from a xorshift generator: 23 of its bits become the
    /// mantissa of a float in `[1, 2)`, which is then spread to `[-1, 1)`.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        // The mask keeps the 23 bits of the mantissa; the exponent of 1.0 makes the float [1, 2).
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

/// The mass of [`one_part`], in kg.
pub const MASS: f32 = 2.0;

/// A body of one part, the pelvis.
pub fn one_part(shape: Shape, friction: f32) -> Body {
    let mut body = doll();
    body.parts.truncate(1);
    body.parts[0].shape = shape;
    body.parts[0].mass = MASS;
    body.parts[0].friction = friction;
    body.joints.clear();
    body.no_contact = None;
    body
}

/// A flat ground.
pub const FLAT: Ground = Ground::Flat { friction: 0.9 };

/// A ground with bumps of ±5 cm.
pub const BUMPY: Ground = Ground::Bumpy {
    friction: 0.9,
    height: 0.05,
    cell: 0.25,
    size: 10.0,
    seed: 7,
};

/// A scene that starts in the rest pose above the origin, without clips, shoves or helper.
pub fn scene(ground: Ground) -> Scene {
    Scene {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "test".to_owned(),
        body: "bodies/test.body.ron".to_owned(),
        ground,
        start: Start {
            position: [0.0, 0.0],
            yaw: 0.0,
            pose: Pose::Rest,
        },
        clips: None,
        shoves: None,
        helper: None,
        seed: 1,
        steps: 600,
    }
}

/// A scene on flat ground that starts in the pose of a clip. The clip does not exist.
pub fn clip_scene() -> Scene {
    let mut scene = scene(FLAT);
    scene.start.pose = Pose::Clip;
    scene.clips = Some(vec![SceneClip {
        file: "walk.clip.json".to_owned(),
        start_step: 0,
        from: None,
        hold: None,
    }]);
    scene
}

/// The body in a scene that starts in the rest pose, with the standard settings.
pub fn world(body: &Body, scene: &Scene) -> World {
    World::new(body, scene, &settings::standard(), None).expect("a valid body and scene")
}

/// The error of a world that cannot be made with the standard settings.
pub fn refused(body: &Body, scene: &Scene, start: Option<&[PartState]>) -> SimError {
    World::new(body, scene, &settings::standard(), start)
        .err()
        .expect("the world is refused")
}

/// A world whose body starts in its rest pose, but 5 m higher, with or without gravity.
pub fn in_the_air(body: &Body, gravity: bool) -> World {
    let mut settings = settings::standard();
    if !gravity {
        settings.gravity = [0.0; 3];
    }
    let mut start = rest_states(body);
    for state in &mut start {
        state.position[1] += 5.0;
    }
    World::new(body, &clip_scene(), &settings, Some(&start)).expect("a valid body and start")
}

/// The header of an episode of the world in the scene. The hashes of its clips are zeros.
pub fn header(world: &World, scene: &Scene) -> Header {
    let no_hash = || ClipHash {
        sha256: "0".repeat(64),
    };
    Header {
        format: FormatName::default(),
        version: FormatVersion::default(),
        body: world.body().clone(),
        scene: scene.clone(),
        clips: scene.clips.iter().flatten().map(|_| no_hash()).collect(),
        controller: "test".to_owned(),
        conditions: None,
        physics: world.settings().clone(),
        commit: "0".repeat(40),
        rewards: Vec::new(),
        start: world.start().to_vec(),
    }
}

/// Every float of a step, in a fixed order.
pub fn floats(step: &Step) -> Vec<f32> {
    // Without `..`, so that a new field of the format cannot be forgotten here.
    let Step {
        step: _,
        parts,
        targets,
        helper,
        contacts,
        rewards,
    } = step;
    let mut out = state_floats(parts);
    out.extend(targets.iter().flat_map(|t| [t.angle, t.velocity]));
    out.extend(helper.force.iter().chain(&helper.torque));
    for contact in contacts {
        out.extend(contact.point.iter().chain(&contact.normal));
        out.push(contact.impulse);
    }
    out.extend(rewards);
    out
}

/// Every float of the states, in a fixed order.
pub fn state_floats(states: &[PartState]) -> Vec<f32> {
    let of_state = |state: &PartState| {
        let vectors = [state.position, state.velocity, state.angular_velocity];
        let numbers = vectors.into_iter().flatten().chain(state.rotation);
        numbers.collect::<Vec<f32>>()
    };
    states.iter().flat_map(of_state).collect()
}

/// The numbers by their bits, so that a comparison is exact: `==` takes 0 and -0 for equal.
pub fn bits(numbers: &[f32]) -> Vec<u32> {
    numbers.iter().map(|n| n.to_bits()).collect()
}
