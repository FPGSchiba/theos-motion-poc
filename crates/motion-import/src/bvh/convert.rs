//! A parsed scene into a raw clip.

use baozi_core::{
    AnimationChannel, AnimationTarget, AnimationValues, AuthoredTransform, EulerOrder, Node,
    NodeId, Scene,
};
use glam::DVec3;
use motion_clips::rotation::{array, array3, vec3};
use motion_formats::clip::{self, Bone, Clip, JointTrack, RootTrack};
use motion_formats::{FormatName, FormatVersion};

use super::{ImportError, ImportOptions, euler, lines};

/// How far a non-root bone's position channels may be from 0 or its `OFFSET` (file units).
const STILL: f32 = 1e-4;
/// The slowest rate a clip may have, in frames/s.
const MIN_RATE: f32 = 1.0;
/// The fastest rate a clip may have, in frames/s.
const MAX_RATE: f32 = 1000.0;
/// A rate this close (relative) to a whole number is that number.
const RATE_SNAP: f64 = 1e-3;

/// What the animation holds for one node.
#[derive(Default)]
struct Tracks<'a> {
    translation: Option<&'a [[f32; 3]]>,
    rotation: Option<(EulerOrder, &'a [[f32; 3]])>,
}

/// The clip of a scene the parser built from `bytes` (which are UTF-8: the parser accepted them).
pub(super) fn clip(
    scene: &Scene,
    bytes: &[u8],
    options: &ImportOptions,
) -> Result<Clip, ImportError> {
    let text = std::str::from_utf8(bytes).map_err(|e| ImportError::Reader(e.to_string()))?;
    let landmarks = lines::landmarks(text);
    if scene.roots.len() > 1 {
        return Err(ImportError::SecondRoot {
            line: landmarks
                .second_root
                .ok_or_else(|| missing("the second ROOT"))?,
        });
    }
    let (frames, duration, tracks) = animation(scene).unwrap_or_default();
    if frames < 2 {
        let line = landmarks.frames.ok_or_else(|| missing("`Frames:`"))?;
        return Err(ImportError::TooFewFrames { line, frames });
    }
    let rows = lines::last_rows(text, frames);
    let bones = bones(scene, &tracks);
    let Some(&(root, _)) = bones.first() else {
        return Err(ImportError::Reader("the file has no joint".into()));
    };
    let unit = options.unit;
    let mut joints = Vec::new();
    for &(index, node) in &bones[1..] {
        let name = node_name(node);
        let track = &tracks[index];
        check_still(name, node, track, &rows)?;
        joints.push(JointTrack {
            joint: name.to_string(),
            rotations: rotations(track)?,
        });
    }
    let clip = Clip {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: options.name.clone(),
        source: options.source.clone(),
        rate: rate(frames, duration, landmarks.frame_time)?,
        body: None,
        cyclic: false,
        skeleton: skeleton(scene, &bones, unit)?,
        root: RootTrack {
            positions: root_positions(&scene.nodes[root], &tracks[root], frames, unit)?,
            rotations: rotations(&tracks[root])?,
        },
        joints,
    };
    clip::validate(&clip)?;
    Ok(clip)
}

/// The number of frames, the duration in s and the tracks of every node, by node index.
fn animation(scene: &Scene) -> Option<(usize, f64, Vec<Tracks<'_>>)> {
    let animation = scene.animations.first()?;
    let mut tracks: Vec<Tracks<'_>> = scene.nodes.iter().map(|_| Tracks::default()).collect();
    let mut frames = 0;
    for AnimationChannel {
        target,
        timestamps,
        values,
        ..
    } in &animation.channels
    {
        let AnimationValues::Vec3(values) = values else {
            continue;
        };
        frames = timestamps.len();
        match *target {
            AnimationTarget::NodeTranslation(id) => tracks[id.index()].translation = Some(values),
            AnimationTarget::NodeEulerRotation { node, order } => {
                tracks[node.index()].rotation = Some((order, values));
            }
            _ => {}
        }
    }
    Some((frames, animation.duration, tracks))
}

/// The nodes that are bones (those with a rotation channel), each after its parent, with their
/// index in the scene.
fn bones<'a>(scene: &'a Scene, tracks: &[Tracks<'_>]) -> Vec<(usize, &'a Node)> {
    scene
        .nodes
        .iter()
        .enumerate()
        .filter(|&(index, _)| tracks[index].rotation.is_some())
        .collect()
}

fn node_name(node: &Node) -> &str {
    node.name.as_deref().unwrap_or_default()
}

fn offset(node: &Node) -> Result<DVec3, ImportError> {
    match &node.transform {
        AuthoredTransform::Trs { translation, .. } => Ok(vec3(translation.to_array())),
        _ => Err(ImportError::Reader("a joint has no OFFSET".into())),
    }
}

fn skeleton(scene: &Scene, bones: &[(usize, &Node)], unit: f64) -> Result<Vec<Bone>, ImportError> {
    bones
        .iter()
        .map(|&(_, node)| {
            Ok(Bone {
                name: node_name(node).to_string(),
                parent: node
                    .parent
                    .map(|id: NodeId| node_name(&scene.nodes[id.index()]).to_string()),
                offset: array3(offset(node)? * unit),
            })
        })
        .collect()
}

/// The root's positions: its position channels (which the parser added to the `OFFSET`) without
/// the `OFFSET`, or the `OFFSET` for a root without position channels.
fn root_positions(
    node: &Node,
    track: &Tracks<'_>,
    frames: usize,
    unit: f64,
) -> Result<Vec<[f32; 3]>, ImportError> {
    let offset = offset(node)?;
    Ok(match track.translation {
        Some(samples) => samples
            .iter()
            .map(|&sample| array3(without_offset(sample, offset) * unit))
            .collect(),
        None => vec![array3(offset * unit); frames],
    })
}

/// A sample the parser made by adding the `OFFSET` (in `f32`), with the `OFFSET` taken off again.
fn without_offset(sample: [f32; 3], offset: DVec3) -> DVec3 {
    let [ox, oy, oz] = array3(offset);
    DVec3::new(
        f64::from(sample[0] - ox),
        f64::from(sample[1] - oy),
        f64::from(sample[2] - oz),
    )
}

fn rotations(track: &Tracks<'_>) -> Result<Vec<[f32; 4]>, ImportError> {
    let (order, angles) = track
        .rotation
        .ok_or_else(|| ImportError::Reader("a bone has no rotation channels".into()))?;
    Ok(angles
        .iter()
        .map(|&a| array(euler::rotation(order, a)))
        .collect())
}

/// A bone other than the root may have position channels only while they stay at 0 or at its
/// `OFFSET`. The first frame chooses which of the two is the reference; the first frame in which
/// the channels are not at it is refused with the line of its row.
fn check_still(
    name: &str,
    node: &Node,
    track: &Tracks<'_>,
    rows: &[usize],
) -> Result<(), ImportError> {
    let Some(samples) = track.translation else {
        return Ok(());
    };
    let offset = array3(offset(node)?);
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= STILL);
    let raw = |sample: [f32; 3]| {
        [
            sample[0] - offset[0],
            sample[1] - offset[1],
            sample[2] - offset[2],
        ]
    };
    let reference = match samples.first().map(|&s| raw(s)) {
        Some(first) if near(first, offset) && !near(first, [0.0; 3]) => offset,
        _ => [0.0; 3],
    };
    for (frame, &sample) in samples.iter().enumerate() {
        if !near(raw(sample), reference) {
            let line = rows.get(frame).copied().unwrap_or(1);
            return Err(ImportError::MovingBone {
                line,
                bone: name.to_string(),
            });
        }
    }
    Ok(())
}

/// Frames per second: `(frames - 1) / duration`, a whole number when within 0.1 %.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a rate and a frame count are small; the file stores the rate in f32"
)]
fn rate(frames: usize, duration: f64, line: Option<usize>) -> Result<f32, ImportError> {
    let bad = |message: &str| match line {
        Some(line) => ImportError::Malformed {
            line,
            message: message.to_string(),
        },
        None => ImportError::Reader(message.to_string()),
    };
    if !(duration.is_finite() && duration > 0.0) {
        return Err(bad("the frame time is not a positive time"));
    }
    let rate = (frames - 1) as f64 / duration;
    let whole = rate.round();
    let snapped = if whole >= 1.0 && (rate - whole).abs() <= RATE_SNAP * rate {
        whole
    } else {
        rate
    };
    let narrow = snapped as f32;
    if (MIN_RATE..=MAX_RATE).contains(&narrow) {
        Ok(narrow)
    } else {
        Err(bad(&format!(
            "the frame time (in seconds) gives {narrow} frames/s, a clip needs {MIN_RATE} to {MAX_RATE}"
        )))
    }
}

fn missing(what: &str) -> ImportError {
    ImportError::Reader(format!(
        "the parser accepted the file, but {what} was not found in it"
    ))
}
