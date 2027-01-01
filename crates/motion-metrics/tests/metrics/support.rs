//! What the tests share. Everything here is synthetic: a made-up body, the walker, and episodes
//! built step by step, so every answer is known.

use std::f32::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};

use motion_formats::body::{self, Axis, Body, Joint, JointAxis, Limits, Motor, Part, Role, Shape};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{
    ClipHash, Contact, ContactOther, EndReason, EpisodeWriter, Header, HelperWrench, PartState,
    Step, Target,
};
use motion_formats::ground::Ground;
use motion_formats::physics::{JointKind, PhysicsSettings};
use motion_formats::results::Measure;
use motion_formats::scene::{self, HelperSettings, Pose, Scene, SceneClip, Start};
use motion_formats::{FormatName, FormatVersion};

use motion_metrics::{Episode, Input, StrikeMode, Totals};

/// The walker: 50 kg, balls of radius 0.0625, friction 0.8, one axis per joint. With gravity
/// `[0, -10, 0]` it weighs 500 N.
pub fn walker() -> Body {
    let part = |name: &str, mass: f32, position: [f32; 3], role: Option<Role>| Part {
        name: name.to_owned(),
        shape: Shape::Ball { radius: 0.0625 },
        mass,
        position,
        friction: 0.8,
        roles: role.map(|r| vec![r]),
    };
    let joint = |name: &str, parent: &str, child: &str, anchor: [f32; 3]| Joint {
        name: name.to_owned(),
        parent: parent.to_owned(),
        child: child.to_owned(),
        anchor,
        frame: None,
        axes: vec![JointAxis {
            axis: Axis::X,
            limits: Limits { min: -PI, max: PI },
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
        name: "walker".to_owned(),
        parts: vec![
            part("pelvis", 10.0, [0.0, 1.0, 0.0], Some(Role::Pelvis)),
            part("chest", 20.0, [0.0, 1.5, 0.0], Some(Role::Chest)),
            part("head", 5.0, [0.0, 1.875, 0.0], Some(Role::Head)),
            part("arm", 3.0, [0.5, 1.5, 0.0], None),
            part("hand", 2.0, [1.0, 1.5, 0.0], Some(Role::Striker)),
            part("left_foot", 5.0, [0.25, 0.0625, 0.0], Some(Role::Foot)),
            part("right_foot", 5.0, [-0.25, 0.0625, 0.0], Some(Role::Foot)),
        ],
        no_contact: None,
        joints: vec![
            joint("spine", "pelvis", "chest", [0.0, 1.25, 0.0]),
            joint("neck", "chest", "head", [0.0, 1.75, 0.0]),
            joint("shoulder", "chest", "arm", [0.25, 1.5, 0.0]),
            joint("wrist", "arm", "hand", [0.75, 1.5, 0.0]),
            joint("left_hip", "pelvis", "left_foot", [0.25, 1.0, 0.0]),
            joint("right_hip", "pelvis", "right_foot", [-0.25, 1.0, 0.0]),
        ],
    };
    assert!(body::validate(&body).is_ok(), "the walker is a valid body");
    body
}

/// The walker at rest on flat ground, scene `flat`, one reward `upright`, gravity `[0, -10, 0]`
/// and 60 steps per second.
pub fn header() -> Header {
    let body = walker();
    let scene = Scene {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "flat".to_owned(),
        body: "data/walker.body.ron".to_owned(),
        ground: Ground::Flat { friction: 0.8 },
        start: Start {
            position: [0.0, 0.0],
            yaw: 0.0,
            pose: Pose::Rest,
        },
        clips: None,
        shoves: None,
        helper: None,
        seed: 0,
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
        physics: PhysicsSettings {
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
        },
        commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        rewards: vec!["upright".to_owned()],
        start,
    }
}

/// [`header`] for a walker that also strikes with `back_hand` on its other side: a limb of one
/// part of 4 kg, with its shoulder at (-0.25, 1.5, 0). It is the last part of the body.
pub fn two_handed() -> Header {
    let mut header = header();
    let body = &mut header.body;
    let hand = &body.parts[index("hand")];
    let back_hand = Part {
        name: "back_hand".to_owned(),
        mass: 4.0,
        position: [-1.0, 1.5, 0.0],
        ..hand.clone()
    };
    let shoulder = Joint {
        name: "back_shoulder".to_owned(),
        parent: "chest".to_owned(),
        child: "back_hand".to_owned(),
        anchor: [-0.25, 1.5, 0.0],
        ..body.joints[0].clone()
    };
    header.start.push(at_rest(back_hand.position));
    body.parts.push(back_hand);
    body.joints.push(shoulder);
    assert!(body::validate(body).is_ok(), "the body is valid");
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

/// `count` steps for `header`: every part at rest where the header starts it, no contact, no
/// helper, zero targets and rewards. `change` may alter step `n`, given as `(n, step)`.
pub fn steps(header: &Header, count: u32, change: impl Fn(u32, &mut Step)) -> Vec<Step> {
    (0..count)
        .map(|n| {
            let mut step = Step {
                step: n,
                parts: header.start.clone(),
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
            };
            change(n, &mut step);
            step
        })
        .collect()
}

/// An episode of the walker that finished, with `steps` steps that `change` may alter.
pub fn episode(steps: u32, change: impl Fn(u32, &mut Step)) -> Episode {
    episode_with(header(), steps, EndReason::Finished, change)
}

/// [`episode`] with its own header and end reason.
pub fn episode_with(
    header: Header,
    count: u32,
    reason: EndReason,
    change: impl Fn(u32, &mut Step),
) -> Episode {
    let collected = self::steps(&header, count, change);
    Episode::new(header, collected, reason).expect("the synthetic episode is valid")
}

/// The place of the part called `part` in the walker.
pub fn index(part: &str) -> usize {
    walker()
        .part_index(part)
        .unwrap_or_else(|| panic!("the walker has no part {part}"))
}

/// A contact of `part` with the ground at `point`: normal up, impulse 1.
pub fn ground_contact(part: &str, point: [f32; 3]) -> Contact {
    Contact {
        part: u32::try_from(index(part)).expect("few parts"),
        other: ContactOther::Ground,
        point,
        normal: [0.0, 1.0, 0.0],
        impulse: 1.0,
    }
}

/// A change for [`episode`] that puts `part` on the ground in step `at`.
pub fn fall_in_step(part: &str, at: u32) -> impl Fn(u32, &mut Step) {
    let part = part.to_owned();
    move |n, step| {
        if n == at {
            step.contacts.push(ground_contact(&part, [0.0; 3]));
        }
    }
}

/// What the metrics read of `episode`: its strikes skipped, no clip to compare with.
pub fn input(episode: &Episode) -> Input<'_> {
    Input {
        episode,
        strikes: StrikeMode::Skip,
        reference: None,
    }
}

/// Every value the totals of `episode` give, with the walker's striker skipped.
pub fn measures(episode: &Episode) -> Vec<Measure> {
    let totals = Totals::of(&input(episode)).expect("the episode can be measured");
    totals
        .measures(&Conditions::default())
        .expect("no condition is reserved")
}

/// The value called `name`, when it is written.
pub fn value(measures: &[Measure], name: &str) -> Option<f64> {
    measures.iter().find(|m| m.name == name).map(|m| m.value)
}

/// The bytes of the file of `episode`.
pub fn bytes(episode: &Episode) -> Vec<u8> {
    let mut writer = EpisodeWriter::new(Vec::new(), episode.header()).expect("a valid header");
    for step in episode.steps() {
        writer.step(step).expect("a valid step");
    }
    writer
        .finish(episode.end().reason)
        .expect("a vector takes it")
}

/// A temporary folder with a space in its name, for scene and episode files.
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

    /// Writes the file `name`, also one in a folder that is not there yet, and gives its path.
    pub fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path.join(name);
        let parent = path.parent().expect("a file in the folder");
        fs::create_dir_all(parent).expect("a folder");
        fs::write(&path, bytes).expect("a file");
        path
    }

    pub fn scene(&self, name: &str, scene: &Scene) -> PathBuf {
        self.write(name, scene::save(scene).expect("a valid scene"))
    }

    /// Writes `episode` as `<name>.episode.msgpack`.
    pub fn episode(&self, name: &str, episode: &Episode) {
        self.write(&format!("{name}.episode.msgpack"), bytes(episode));
    }
}

/// Number conditions from `(name, value)` pairs.
pub fn numbers(list: &[(&str, f64)]) -> Conditions {
    let pairs = list
        .iter()
        .map(|(name, n)| ((*name).to_owned(), ConditionValue::Number(*n)));
    Conditions::new(pairs.collect())
}

/// The header of an episode of the scene `scene` with `seed`.
pub fn header_of(scene: &str, seed: u64) -> Header {
    let mut header = header();
    scene.clone_into(&mut header.scene.name);
    header.scene.seed = seed;
    header
}

/// `header` with the conditions `conditions`.
pub fn with_conditions(header: Header, conditions: Conditions) -> Header {
    Header {
        conditions: Some(conditions),
        ..header
    }
}

/// An episode of `count` steps in which the helper lifts with `force` newtons.
pub fn lifted(header: Header, count: u32, force: f32) -> Episode {
    episode_with(header, count, EndReason::Finished, |_, step| {
        step.helper.force = [0.0, force, 0.0];
    })
}

/// An episode of 30 steps without any help.
pub fn still(header: Header) -> Episode {
    lifted(header, 30, 0.0)
}

/// The settings of a helper that lifts with at most `max_up_force` newtons.
pub fn helper(max_up_force: f32) -> HelperSettings {
    HelperSettings {
        hip_height: 1.0,
        stiffness: 100.0,
        damping: 10.0,
        side_stiffness: 100.0,
        side_damping: 10.0,
        upright_stiffness: 100.0,
        upright_damping: 10.0,
        max_up_force,
        max_side_force: 100.0,
        max_upright_torque: 100.0,
    }
}

/// `header`, whose chest strikes as well: a striker without a limb.
pub fn chest_strikes(header: Header) -> Header {
    let mut header = header;
    header.body.parts[index("chest")].roles = Some(vec![Role::Chest, Role::Striker]);
    header
}

/// `header`, whose scene plays one clip with the hash `digit` 64 times.
pub fn with_clip(header: Header, digit: &str) -> Header {
    let mut header = header;
    header.scene.clips = Some(vec![SceneClip {
        file: "clips/synthetic.clip.json".to_owned(),
        start_step: 0,
        from: None,
        hold: None,
    }]);
    header.clips = vec![ClipHash {
        sha256: digit.repeat(64),
    }];
    header
}
