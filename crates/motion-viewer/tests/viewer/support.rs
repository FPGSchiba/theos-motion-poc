//! Helpers of the picture tests. The doll and every state made here are synthetic.

use motion_formats::body::Body;
use motion_formats::episode::{EpisodeReader, Header, HelperWrench, PartState, Step, Target};
use motion_viewer::picture::{Painter, Picture};

/// The weight of the doll: 10 + 20 + 4 + 3 + 0.5 kg.
pub const DOLL_MASS: f32 = 37.5;
pub const IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// The header of the example episode, its body and scene as simulated, with the doll at rest.
pub fn doll_header() -> Header {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/contracts/examples/fall.episode.msgpack"
    );
    let file = std::fs::File::open(path).expect("the example episode exists");
    let header = EpisodeReader::new(file)
        .expect("a valid example")
        .header()
        .clone();
    let start = rest_states(&header.body);
    Header { start, ..header }
}

/// The doll with its parts and joints in another order: the pelvis is `parts[2]` and every joint
/// is listed before its parent's joint.
pub fn child_first_header() -> Header {
    let header = doll_header();
    let order = [1, 3, 0, 4, 2];
    let parts = order.map(|i| header.body.parts[i].clone()).to_vec();
    let mut joints = header.body.joints.clone();
    joints.reverse();
    let body = Body {
        parts,
        joints,
        ..header.body.clone()
    };
    let start = rest_states(&body);
    Header {
        body,
        start,
        ..header
    }
}

/// Every part at its rest position, without rotation or motion.
pub fn rest_states(body: &Body) -> Vec<PartState> {
    body.parts
        .iter()
        .map(|part| PartState {
            position: part.position,
            rotation: IDENTITY,
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        })
        .collect()
}

/// A step `n` of the doll at rest: no targets bent, no helper, no contacts.
pub fn rest_step(header: &Header, n: u32) -> Step {
    Step {
        step: n,
        parts: rest_states(&header.body),
        targets: vec![
            Target {
                angle: 0.0,
                velocity: 0.0
            };
            header.body.axis_count()
        ],
        helper: HelperWrench {
            force: [0.0; 3],
            torque: [0.0; 3],
        },
        contacts: Vec::new(),
        rewards: vec![0.0; header.rewards.len()],
    }
}

/// A painter and the picture of one step.
pub fn paint(header: &Header, step: &Step) -> Picture {
    Painter::new(header)
        .expect("a valid header")
        .step(step)
        .expect("a step that fits")
}

pub fn close(a: &[f32], b: &[f32], tolerance: f32) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p - q).abs() <= tolerance)
}
