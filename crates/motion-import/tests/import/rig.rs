//! Synthetic source clips for the retargeting tests, made from the stand-in body.
//!
//! A [`Rig`] is a source skeleton: the body's joints scaled by `size`, with every bone's own axes
//! turned by a fixed turn (so that the zero pose is bent and the T-pose is not the zero pose),
//! optionally with a collarbone between chest and arm and a root bone that is not at the pelvis
//! centre. [`Rig::clip`] writes the motion of a target (part rotations of our body) into this
//! skeleton; retargeting it with [`Rig::map`] has to give the target back.

use glam::{DQuat, DVec3};
use motion_clips::rotation::{array, array3, exp, vec3};
use motion_formats::body::{self, Body, Role};
use motion_formats::clip::{Bone, Clip, JointTrack, RootTrack, Source};
use motion_formats::{FormatName, FormatVersion};
use motion_import::map::{JointMap, PartMap};

const STANDIN: &str = include_str!("../../../motion-clips/tests/fixtures/standin.body.ron");

/// The stand-in body of the clip tests.
pub fn standin() -> Body {
    body::load(STANDIN).expect("the stand-in body loads")
}

/// The stand-in body without the role `Foot`.
pub fn footless() -> Body {
    let mut body = standin();
    for part in &mut body.parts {
        if let Some(roles) = &mut part.roles {
            roles.retain(|role| *role != Role::Foot);
        }
    }
    body
}

/// The motion of the body: where the pelvis is and the rotation of every joint, per frame.
pub struct Target {
    pub positions: Vec<DVec3>,
    pub rotations: Vec<DQuat>,
    /// `joints[frame][joint of the body]`.
    pub joints: Vec<Vec<DQuat>>,
}

impl Target {
    /// Every joint in the rest pose; the pelvis stays where the body has it.
    pub fn at_rest(body: &Body, frames: usize) -> Self {
        let pelvis = vec3(body.parts[body.pelvis().expect("a pelvis")].position);
        Self {
            positions: vec![pelvis; frames],
            rotations: vec![DQuat::IDENTITY; frames],
            joints: vec![vec![DQuat::IDENTITY; body.joints.len()]; frames],
        }
    }

    /// A moving target in which every joint turns only about its own axes.
    pub fn moving(body: &Body, frames: usize) -> Self {
        let rest = Self::at_rest(body, frames);
        let joints = (0..frames)
            .map(|f| {
                body.joints
                    .iter()
                    .enumerate()
                    .map(|(j, joint)| {
                        let mut v = DVec3::ZERO;
                        for (a, axis) in joint.axes.iter().enumerate() {
                            #[expect(clippy::cast_precision_loss, reason = "tiny test numbers")]
                            let angle = 0.15 * ((j * 3 + a + f) % 5) as f64 - 0.3;
                            v[axis.axis.index()] = angle;
                        }
                        exp(v)
                    })
                    .collect()
            })
            .collect();
        let moves = |f: usize| {
            #[expect(clippy::cast_precision_loss, reason = "tiny test numbers")]
            let f = f as f64;
            DVec3::new(0.1 * f, 0.01 * f, 0.05 * f)
        };
        Self {
            positions: rest
                .positions
                .iter()
                .enumerate()
                .map(|(f, p)| *p + moves(f))
                .collect(),
            rotations: (0..frames)
                .map(|f| exp(moves(f) * 2.0 + DVec3::new(0.0, 0.2, -0.1)))
                .collect(),
            joints,
        }
    }

    /// The same target with the rotation of one joint set in every frame.
    pub fn with_joint(mut self, body: &Body, joint: &str, rotation: DQuat) -> Self {
        let at = body
            .joints
            .iter()
            .position(|j| j.name == joint)
            .expect("a joint of the body");
        for frame in &mut self.joints {
            frame[at] = rotation;
        }
        self
    }
}

/// A source skeleton for the body.
#[derive(Clone)]
pub struct Rig {
    pub body: Body,
    /// The source is the body times this: longer legs, a longer skeleton.
    pub size: f64,
    /// The fixed turn `C` of every part: part axes written in the bone's axes.
    pub turns: Vec<DQuat>,
    /// A bone between the chest and each upper arm.
    pub collars: bool,
    /// Where the root bone sits from the pelvis centre in the T-pose.
    pub root_from_pelvis: DVec3,
    /// Added to the height of the source's root, in source metres.
    pub lift: f64,
    /// Extra factors for single bones: the offset of the bone of a part (its distance from its
    /// parent bone) is multiplied by it.
    pub bone_scales: Vec<(&'static str, f64)>,
}

/// One bone of the source.
struct SourceBone {
    name: String,
    parent: Option<usize>,
    /// The part whose world rotation the bone follows, or the bone it follows turned by a fixed
    /// rotation (a collarbone).
    follows: Follows,
    origin: DVec3,
    t_pose: DQuat,
}

enum Follows {
    Part(usize),
    Bone(usize, DQuat),
}

impl Rig {
    pub fn new(body: Body) -> Self {
        let parts = body.parts.len();
        Self {
            body,
            size: 1.0,
            turns: vec![DQuat::IDENTITY; parts],
            collars: false,
            root_from_pelvis: DVec3::ZERO,
            lift: 0.0,
            bone_scales: Vec::new(),
        }
    }

    /// Lengthens single bones: the offset of the bone of each named part is scaled.
    pub fn with_bone_scales(self, bone_scales: &[(&'static str, f64)]) -> Self {
        Self {
            bone_scales: bone_scales.to_vec(),
            ..self
        }
    }

    pub fn sized(self, size: f64) -> Self {
        Self { size, ..self }
    }

    pub fn turned(self, turns: Vec<DQuat>) -> Self {
        Self { turns, ..self }
    }

    pub fn with_collars(self) -> Self {
        Self {
            collars: true,
            ..self
        }
    }

    pub fn root_from_pelvis(self, root_from_pelvis: DVec3) -> Self {
        Self {
            root_from_pelvis,
            ..self
        }
    }

    pub fn lifted(self, lift: f64) -> Self {
        Self { lift, ..self }
    }

    /// The name of the bone of a part.
    pub fn bone_name(part: &str) -> String {
        format!("Bone_{part}")
    }

    /// The joint map of this rig; `ankle_height` is that of the source, in its metres.
    pub fn map(&self, ankle_height: f64) -> JointMap {
        JointMap {
            version: 1,
            ankle_height,
            parts: self
                .body
                .parts
                .iter()
                .zip(&self.turns)
                .map(|(part, turn)| PartMap {
                    part: part.name.clone(),
                    bone: Self::bone_name(&part.name),
                    x: (*turn * DVec3::X).to_array(),
                    y: (*turn * DVec3::Y).to_array(),
                })
                .collect(),
        }
    }

    fn bone_scale(&self, bone: &str) -> f64 {
        self.bone_scales
            .iter()
            .find(|(part, _)| Self::bone_name(part) == bone)
            .map_or(1.0, |(_, factor)| *factor)
    }

    fn bones(&self) -> Vec<SourceBone> {
        let body = &self.body;
        let pelvis = body.pelvis().expect("a pelvis");
        let mut bones = vec![SourceBone {
            name: Self::bone_name(&body.parts[pelvis].name),
            parent: None,
            follows: Follows::Part(pelvis),
            origin: vec3(body.parts[pelvis].position) + self.root_from_pelvis,
            t_pose: self.turns[pelvis].inverse(),
        }];
        let mut at_part = vec![usize::MAX; body.parts.len()];
        at_part[pelvis] = 0;
        let mut open = vec![pelvis];
        while let Some(parent) = open.pop() {
            for joint in body
                .joints
                .iter()
                .filter(|j| j.parent == body.parts[parent].name)
            {
                let child = body.part_index(&joint.child).expect("a child part");
                let mut parent_bone = at_part[parent];
                if self.collars && joint.name.ends_with("shoulder") {
                    bones.push(SourceBone {
                        name: format!("Collar_{}", joint.child),
                        parent: Some(parent_bone),
                        follows: Follows::Bone(parent_bone, exp(DVec3::new(0.4, -0.2, 0.3))),
                        origin: vec3(joint.anchor),
                        t_pose: bones[parent_bone].t_pose,
                    });
                    parent_bone = bones.len() - 1;
                }
                at_part[child] = bones.len();
                bones.push(SourceBone {
                    name: Self::bone_name(&body.parts[child].name),
                    parent: Some(parent_bone),
                    follows: Follows::Part(child),
                    origin: vec3(joint.anchor),
                    t_pose: self.turns[child].inverse(),
                });
                open.push(child);
            }
        }
        bones
    }

    /// The motion of `target` as a raw clip of this skeleton, at 30 frames/s.
    pub fn clip(&self, target: &Target) -> Clip {
        let bones = self.bones();
        let skeleton = bones
            .iter()
            .map(|bone| Bone {
                name: bone.name.clone(),
                parent: bone.parent.map(|p| bones[p].name.clone()),
                offset: array3(match bone.parent {
                    None => DVec3::ZERO,
                    Some(p) => {
                        bones[p].t_pose.inverse()
                            * (bone.origin - bones[p].origin)
                            * self.size
                            * self.bone_scale(&bone.name)
                    }
                }),
            })
            .collect();
        let frames = target.positions.len();
        let mut tracks: Vec<Vec<[f32; 4]>> = vec![Vec::new(); bones.len()];
        let mut positions = Vec::new();
        for frame in 0..frames {
            let worlds = self.bone_rotations(&bones, target, frame);
            for (i, bone) in bones.iter().enumerate() {
                let local = bone
                    .parent
                    .map_or(worlds[i], |p| worlds[p].inverse() * worlds[i]);
                tracks[i].push(array(local));
            }
            let root = target.positions[frame] + target.rotations[frame] * self.root_from_pelvis;
            positions.push(array3(root * self.size + DVec3::new(0.0, self.lift, 0.0)));
        }
        let mut tracks = tracks.into_iter();
        let root_rotations = tracks.next().expect("the root has a track");
        Clip {
            format: FormatName::default(),
            version: FormatVersion::default(),
            name: "synthetic".into(),
            source: Source {
                title: "Synthetic test clip".into(),
                url: "https://example.invalid/synthetic".into(),
                licence: "CC0-1.0".into(),
                file: None,
            },
            rate: 30.0,
            body: None,
            cyclic: false,
            skeleton,
            root: RootTrack {
                positions,
                rotations: root_rotations,
            },
            joints: bones[1..]
                .iter()
                .zip(tracks)
                .map(|(bone, rotations)| JointTrack {
                    joint: bone.name.clone(),
                    rotations,
                })
                .collect(),
        }
    }

    /// The world rotation of every bone in one frame.
    fn bone_rotations(&self, bones: &[SourceBone], target: &Target, frame: usize) -> Vec<DQuat> {
        let body = &self.body;
        let pelvis = body.pelvis().expect("a pelvis");
        let mut parts = vec![DQuat::IDENTITY; body.parts.len()];
        parts[pelvis] = target.rotations[frame];
        let mut open = vec![pelvis];
        while let Some(parent) = open.pop() {
            for (j, joint) in body.joints.iter().enumerate() {
                if joint.parent == body.parts[parent].name {
                    let child = body.part_index(&joint.child).expect("a child part");
                    parts[child] = parts[parent] * target.joints[frame][j];
                    open.push(child);
                }
            }
        }
        let mut worlds: Vec<DQuat> = Vec::new();
        for bone in bones {
            worlds.push(match bone.follows {
                Follows::Part(part) => parts[part] * self.turns[part].inverse(),
                Follows::Bone(other, extra) => worlds[other] * extra,
            });
        }
        worlds
    }
}

/// The largest difference between two rotations, taking `q` and `-q` as the same.
pub fn difference(a: DQuat, b: DQuat) -> f64 {
    let gap = |b: DQuat| {
        (a.x - b.x)
            .abs()
            .max((a.y - b.y).abs())
            .max((a.z - b.z).abs())
            .max((a.w - b.w).abs())
    };
    gap(b).min(gap(-b))
}
