//! What the tests of every format share: finding the files of `docs/contracts/` and reading the
//! paths of an error.

use std::collections::BTreeMap;
use std::path::PathBuf;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{
    ClipHash, Contact, ContactOther, EndReason, EpisodeWriter, Header, HelperWrench, PartState,
    Step, Target,
};
use motion_formats::physics::{JointKind, PhysicsSettings};
use motion_formats::{FormatError, FormatName, FormatVersion, body, scene};

/// The folder `docs/contracts/` of the workspace.
pub fn contracts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("contracts")
}

/// The text of the example file `name` in `docs/contracts/examples/`.
pub fn example(name: &str) -> String {
    let path = contracts_dir().join("examples").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The text of the page `name` in `docs/contracts/`.
pub fn page(name: &str) -> String {
    let path = contracts_dir().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// `text` with the first `from` replaced by `to`. Fails when `from` is not in the text, so a
/// changed example cannot turn a test into one that tests nothing.
pub fn change(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "the text does not contain {from:?}");
    text.replacen(from, to, 1)
}

/// The paths of the problems of an `Invalid` error; empty for `Ok`. Fails for any other error, a
/// parse error included, so a test that expects a broken rule cannot pass on a parse error.
pub fn paths(result: Result<(), FormatError>) -> Vec<String> {
    match result {
        Ok(()) => Vec::new(),
        Err(FormatError::Invalid(problems)) => problems.into_iter().map(|p| p.path).collect(),
        Err(other) => panic!("expected a broken rule, got: {other}"),
    }
}

/// The path of a `Parse` error. Fails for `Ok` and for any other error.
pub fn parse_path(result: Result<(), FormatError>) -> String {
    match result {
        Err(FormatError::Parse { path, .. }) => path,
        other => panic!("expected a parse error, got: {other:?}"),
    }
}

/// The bytes of the example file `name` in `docs/contracts/examples/`.
pub fn example_bytes(name: &str) -> Vec<u8> {
    let path = contracts_dir().join("examples").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The header of the example episode: the example doll and scene, two clip hashes, two rewards and
/// the condition `control_delay_steps`. Only constants, so its bytes are the same on every OS.
pub fn episode_header() -> Header {
    let body = body::load(&example("doll.body.ron")).expect("the doll loads");
    let scene = scene::load(&example("bumps.scene.ron")).expect("the scene loads");
    let start = (0..body.parts.len()).map(|i| part_state(i, 0)).collect();
    Header {
        format: FormatName::default(),
        version: FormatVersion::default(),
        body,
        scene,
        clips: vec![
            ClipHash {
                sha256: "0123456789abcdef".repeat(4),
            },
            ClipHash {
                sha256: "fedcba9876543210".repeat(4),
            },
        ],
        controller: "scripted-fall".to_owned(),
        conditions: Some(Conditions::new(BTreeMap::from([(
            "control_delay_steps".to_owned(),
            ConditionValue::Number(2.0),
        )]))),
        physics: PhysicsSettings {
            rapier_version: "0.36.1".to_owned(),
            features: ["dim3", "f32", "std"].map(str::to_owned).to_vec(),
            steps_per_second: 60,
            gravity: [0.0, -9.81, 0.0],
            joints: JointKind::Impulse,
            solver_iterations: 8,
            internal_pgs_iterations: 1,
            stabilization_iterations: 1,
            warmstart_joints: true,
            max_ccd_substeps: 1,
        },
        commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        rewards: vec!["upright".to_owned(), "effort".to_owned()],
        start,
    }
}

/// A part state made of products of small whole numbers and quarters: exact in `f32`.
fn part_state(part: usize, step: u32) -> PartState {
    let x = f32::from(u16::try_from(part).expect("few parts")) * 0.25;
    let t = f32::from(u16::try_from(step).expect("few steps"));
    PartState {
        position: [x, 1.0 - 0.125 * t, 0.5 * t],
        rotation: [0.0, 0.0, 0.0, 1.0],
        velocity: [0.0, -0.125, 0.5],
        angular_velocity: [0.25 * t, 0.0, 0.0],
    }
}

/// Step `n` of the example episode, shaped by the body of `header`: step 1 has a
/// contact with the ground and step 2 one between two parts.
pub fn episode_step(header: &Header, n: u32) -> Step {
    let contacts = match n {
        1 => vec![Contact {
            part: 0,
            other: ContactOther::Ground,
            point: [0.0, 0.0, 0.5],
            normal: [0.0, 1.0, 0.0],
            impulse: 0.75,
        }],
        2 => vec![Contact {
            part: 3,
            other: ContactOther::Part(4),
            point: [0.5, 0.5, 1.0],
            normal: [1.0, 0.0, 0.0],
            impulse: 0.25,
        }],
        _ => Vec::new(),
    };
    Step {
        step: n,
        parts: (0..header.body.parts.len())
            .map(|i| part_state(i, n + 1))
            .collect(),
        targets: (0..header.body.axis_count())
            .map(|_| Target {
                angle: 0.125,
                velocity: 0.0,
            })
            .collect(),
        helper: HelperWrench {
            force: [0.0, 5.0, 0.0],
            torque: [0.0, 0.0, 0.5],
        },
        contacts,
        rewards: vec![1.0, -0.5],
    }
}

/// The steps of the example episode: three.
pub fn episode_steps(header: &Header) -> Vec<Step> {
    (0..3).map(|n| episode_step(header, n)).collect()
}

/// An episode written to bytes: the header, the steps and an end with `reason`.
pub fn write_episode(header: &Header, steps: &[Step], reason: EndReason) -> Vec<u8> {
    let mut writer = EpisodeWriter::new(Vec::new(), header).expect("the header is valid");
    for step in steps {
        writer.step(step).expect("the step is valid");
    }
    writer.finish(reason).expect("the end is written")
}

/// The bytes of the example episode.
pub fn episode_bytes() -> Vec<u8> {
    let header = episode_header();
    write_episode(&header, &episode_steps(&header), EndReason::Fell)
}

/// A header of the smallest valid episode: two parts, one axis, one reward, no clips. Built in
/// code, so the damage tests that read it many times stay fast.
pub fn small_header() -> Header {
    let body = body::load(
        r#"(format: "body", version: 1, name: "pair",
        parts: [
            (name: "pelvis", shape: Ball(radius: 0.1), mass: 1.0, position: (0.0, 0.1, 0.0),
             friction: 0.5, roles: [Pelvis]),
            (name: "chest", shape: Ball(radius: 0.1), mass: 1.0, position: (0.0, 0.4, 0.0),
             friction: 0.5),
        ],
        joints: [
            (name: "spine", parent: "pelvis", child: "chest", anchor: (0.0, 0.25, 0.0),
             axes: [(axis: X, limits: (min: -0.5, max: 0.5),
                     motor: (stiffness: 10.0, damping: 1.0, max_torque: 5.0))]),
        ])"#,
    )
    .expect("the small body loads");
    let scene = scene::load(
        r#"(format: "scene", version: 2, name: "flat", body: "a/b.body.ron",
        ground: Flat(friction: 0.8), start: (position: (0.0, 0.0), yaw: 0.0, pose: Rest),
        seed: 0, steps: 2)"#,
    )
    .expect("the small scene loads");
    Header {
        body,
        scene,
        clips: Vec::new(),
        rewards: vec!["upright".to_owned()],
        start: (0..2).map(|i| part_state(i, 0)).collect(),
        ..episode_header()
    }
}

/// Two steps for [`small_header`]: a contact with the ground and one between the two parts.
pub fn small_steps(header: &Header) -> Vec<Step> {
    let step = |n: u32, other: ContactOther| Step {
        step: n,
        parts: (0..2).map(|i| part_state(i, n + 1)).collect(),
        targets: vec![Target {
            angle: 0.125,
            velocity: 0.0,
        }],
        helper: HelperWrench {
            force: [0.0, 5.0, 0.0],
            torque: [0.0; 3],
        },
        contacts: vec![Contact {
            part: 0,
            other,
            point: [0.0, 0.0, 0.5],
            normal: [0.0, 1.0, 0.0],
            impulse: 0.75,
        }],
        rewards: vec![1.0],
    };
    assert_eq!(header.body.parts.len(), 2, "steps for the small header");
    vec![
        step(0, ContactOther::Ground),
        step(1, ContactOther::Part(1)),
    ]
}

/// The bytes of the small episode.
pub fn small_episode_bytes() -> Vec<u8> {
    let header = small_header();
    write_episode(&header, &small_steps(&header), EndReason::Finished)
}
