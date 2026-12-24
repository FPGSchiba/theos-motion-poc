//! Synthetic data for the tests of `motion measure`: a made-up body of 50 kg (500 N at gravity
//! 10 m/s²) with a striker, scenes and episodes of it that stand still while a helper lifts.
//! Nothing here was simulated.

use std::fs;
use std::path::{Path, PathBuf};

use motion_formats::body::{self, Axis, Body, Joint, JointAxis, Limits, Motor, Part, Role, Shape};
use motion_formats::episode::{
    EndReason, EpisodeWriter, Header, HelperWrench, PartState, Step, Target,
};
use motion_formats::ground::Ground;
use motion_formats::physics::{JointKind, PhysicsSettings};
use motion_formats::scene::{self, Pose, Start};
use motion_formats::{FormatName, FormatVersion};

/// Steps of an episode.
const STEPS: u32 = 30;

/// A pelvis of 40 kg, a chest of 5 kg and a hand of 5 kg that strikes, one joint to each.
fn body() -> Body {
    let part = |name: &str, mass: f32, y: f32, roles: Vec<Role>| Part {
        name: name.to_owned(),
        shape: Shape::Ball { radius: 0.0625 },
        mass,
        position: [0.0, y, 0.0],
        friction: 0.8,
        roles: Some(roles),
    };
    let joint = |name: &str, parent: &str, child: &str, y: f32| Joint {
        name: name.to_owned(),
        parent: parent.to_owned(),
        child: child.to_owned(),
        anchor: [0.0, y, 0.0],
        frame: None,
        axes: vec![JointAxis {
            axis: Axis::X,
            limits: Limits {
                min: -3.0,
                max: 3.0,
            },
            motor: Motor {
                stiffness: 0.0,
                damping: 0.0,
                max_torque: 0.0,
            },
        }],
    };
    let body = Body {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "mini".to_owned(),
        parts: vec![
            part("pelvis", 40.0, 1.0, vec![Role::Pelvis]),
            part("chest", 5.0, 1.5, vec![Role::Chest]),
            part("hand", 5.0, 1.75, vec![Role::Striker]),
        ],
        no_contact: None,
        joints: vec![
            joint("spine", "pelvis", "chest", 1.25),
            joint("shoulder", "chest", "hand", 1.6),
        ],
    };
    assert!(body::validate(&body).is_ok(), "the body is valid");
    body
}

/// The header of an episode of the scene `scene` with `seed`.
pub fn header(scene: &str, seed: u64) -> Header {
    let body = body();
    let scene = scene::Scene {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: scene.to_owned(),
        body: "data/mini.body.ron".to_owned(),
        ground: Ground::Flat { friction: 0.8 },
        start: Start {
            position: [0.0, 0.0],
            yaw: 0.0,
            pose: Pose::Rest,
        },
        clips: None,
        shoves: None,
        helper: None,
        seed,
        steps: 600,
    };
    assert!(scene::validate(&scene).is_ok(), "the scene is valid");
    let start = body.parts.iter().map(|p| at_rest(p.position)).collect();
    Header {
        format: FormatName::default(),
        version: FormatVersion::default(),
        body,
        scene,
        clips: Vec::new(),
        controller: "synthetic".to_owned(),
        conditions: None,
        physics: physics(),
        commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        rewards: vec!["upright".to_owned()],
        start,
    }
}

/// The settings of the episodes.
pub fn physics() -> PhysicsSettings {
    PhysicsSettings {
        rapier_version: "0.36.1".to_owned(),
        features: ["dim3", "f32", "std"].map(str::to_owned).to_vec(),
        steps_per_second: 60,
        gravity: [0.0, -10.0, 0.0],
        joints: JointKind::Impulse,
        solver_iterations: 8,
        internal_pgs_iterations: 1,
        stabilization_iterations: 1,
        warmstart_joints: true,
        max_ccd_substeps: 1,
    }
}

/// `header`, whose chest strikes as well: a striker without a limb.
pub fn chest_strikes(header: Header) -> Header {
    let mut header = header;
    header.body.parts[1].roles = Some(vec![Role::Chest, Role::Striker]);
    header
}

fn at_rest(position: [f32; 3]) -> PartState {
    PartState {
        position,
        rotation: [0.0, 0.0, 0.0, 1.0],
        velocity: [0.0; 3],
        angular_velocity: [0.0; 3],
    }
}

/// The bytes of an episode file of [`STEPS`] steps in which the helper lifts with `force` newtons.
pub fn episode(header: &Header, force: f32) -> Vec<u8> {
    steps_of(header, force, false)
}

/// The bytes of an episode file that is broken in its last step: a position is NaN.
pub fn broken_episode(header: &Header) -> Vec<u8> {
    steps_of(header, 0.0, true)
}

fn steps_of(header: &Header, force: f32, broken: bool) -> Vec<u8> {
    let mut writer = EpisodeWriter::new(Vec::new(), header).expect("a valid header");
    for n in 0..STEPS {
        let mut parts = header.start.clone();
        if broken && n == STEPS - 1 {
            parts[0].position[0] = f32::NAN;
        }
        let step = Step {
            step: n,
            parts,
            targets: vec![
                Target {
                    angle: 0.0,
                    velocity: 0.0
                };
                header.body.axis_count()
            ],
            helper: HelperWrench {
                force: [0.0, force, 0.0],
                torque: [0.0; 3],
            },
            contacts: Vec::new(),
            rewards: vec![0.0],
        };
        writer.step(&step).expect("a valid step");
    }
    writer
        .finish(EndReason::Finished)
        .expect("a vector takes it")
}

/// A temporary folder with a space in its name.
pub struct Folder {
    /// Removes everything when it is dropped.
    _root: tempfile::TempDir,
    path: PathBuf,
}

impl Folder {
    pub fn new() -> Self {
        let root = tempfile::tempdir().expect("a temporary folder");
        let path = root.path().join("a run");
        fs::create_dir(&path).expect("a folder");
        Self { _root: root, path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes the file `name`, also in a folder that is not there yet, and gives its path.
    pub fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path.join(name);
        fs::create_dir_all(path.parent().expect("a file in the folder")).expect("a folder");
        fs::write(&path, bytes).expect("a file");
        path
    }

    /// Writes the scene of `header` as `<scene>.scene.ron`.
    pub fn scene(&self, header: &Header) -> PathBuf {
        let text = scene::save(&header.scene).expect("a valid scene");
        self.write(&format!("{}.scene.ron", header.scene.name), text)
    }

    /// Writes a broken episode file `<name>.episode.msgpack` of `header`.
    pub fn broken_episode(&self, name: &str, header: &Header) {
        self.write(&format!("{name}.episode.msgpack"), broken_episode(header));
    }

    /// Writes an episode file `<name>.episode.msgpack` of `header` lifted with `force`.
    pub fn episode(&self, name: &str, header: &Header, force: f32) {
        self.write(&format!("{name}.episode.msgpack"), episode(header, force));
    }
}
