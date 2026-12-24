//! The joint position error against a clip, and the pelvis drift (spec §5.6).

use glam::DVec3;

use crate::error::MetricsError;
use crate::geometry::{Anchor, carried_by, is_rotation, vec3};
use crate::measured::Measured;
use crate::number::as_f64;
use crate::totals::{Input, Metric, Value};

/// Centimetres in a metre.
const CM: f64 = 100.0;

/// The position and rotation of one part of the clip in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartPose {
    /// The centre of the part, in m.
    pub position: [f32; 3],
    /// The rotation of the part as a quaternion `[x, y, z, w]`.
    pub rotation: [f32; 4],
}

/// The poses of a clip, step by step, to compare an episode with.
#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    steps: Vec<Option<Vec<PartPose>>>,
}

impl Reference {
    /// A reference with one entry per step, each holding the pose of every part in body order at
    /// the time `(n+1)·dt`, or `None` where the clip has no pose. An episode with more steps than
    /// the reference has no pose for the rest.
    #[must_use]
    pub fn new(steps: Vec<Option<Vec<PartPose>>>) -> Self {
        Self { steps }
    }

    /// The pose in step `n`, if the clip has one.
    fn pose(&self, n: usize) -> Option<&[PartPose]> {
        self.steps.get(n)?.as_deref()
    }
}

/// The sums of the errors and drifts of the compared steps.
#[derive(Debug, Clone, Default)]
pub(crate) struct JointError {
    steps: u64,
    /// The sum over compared steps of the sum of the errors of the joints, in m.
    errors: f64,
    joints: u64,
    /// The sum over compared steps of the drift, in m.
    drifts: f64,
    seconds: f64,
}

impl Metric for JointError {
    fn of(input: &Input<'_>, measured: &Measured<'_>) -> Result<Self, MetricsError> {
        let Some(reference) = input.reference else {
            return Ok(Self::default());
        };
        let body = &measured.header().body;
        // A body always has a pelvis: `Measured` found its fall by it.
        let Some(pelvis) = body.pelvis() else {
            return Ok(Self::default());
        };
        let joints: Vec<Anchor> = body
            .joints
            .iter()
            .filter_map(|joint| Anchor::of(body, joint))
            .collect();
        let mut sum = Self::default();
        for (n, step) in measured.steps().iter().enumerate() {
            let Some(pose) = reference.pose(n) else {
                continue;
            };
            check(pose, body.parts.len(), n)?;
            let own: Vec<PartPose> = step
                .parts
                .iter()
                .map(|state| PartPose {
                    position: state.position,
                    rotation: state.rotation,
                })
                .collect();
            sum = sum.add(Self::compare(&own, pose, pelvis, &joints));
        }
        let seconds = as_f64(sum.steps) / f64::from(measured.header().physics.steps_per_second);
        Ok(Self { seconds, ..sum })
    }

    fn add(self, other: Self) -> Self {
        Self {
            steps: self.steps + other.steps,
            errors: self.errors + other.errors,
            joints: self.joints + other.joints,
            drifts: self.drifts + other.drifts,
            seconds: self.seconds + other.seconds,
        }
    }

    fn values(&self) -> Vec<Value> {
        let mut values = vec![Value::new("compared_time", self.seconds, "s")];
        if self.joints > 0 {
            let mean = self.errors / as_f64(self.joints);
            values.push(Value::new("joint_error", CM * mean, "cm"));
        }
        if self.steps > 0 {
            let mean = self.drifts / as_f64(self.steps);
            values.push(Value::new("pelvis_drift", CM * mean, "cm"));
        }
        values
    }
}

impl JointError {
    /// The sums of one compared step: the body in `own` against the clip in `pose`.
    fn compare(own: &[PartPose], pose: &[PartPose], pelvis: usize, joints: &[Anchor]) -> Self {
        let (own_pelvis, clip_pelvis) = (vec3(&own[pelvis].position), vec3(&pose[pelvis].position));
        let errors = joints
            .iter()
            .map(|joint| {
                let mine = place(joint, own) - own_pelvis;
                let theirs = place(joint, pose) - clip_pelvis;
                (mine - theirs).length()
            })
            .sum();
        let apart = own_pelvis - clip_pelvis;
        Self {
            steps: 1,
            errors,
            joints: u64::try_from(joints.len()).unwrap_or(u64::MAX),
            drifts: apart.x.hypot(apart.z),
            seconds: 0.0,
        }
    }
}

/// Where the anchor of a joint is when the parts are in `pose`.
fn place(anchor: &Anchor, pose: &[PartPose]) -> DVec3 {
    let part = &pose[anchor.child];
    carried_by(&part.position, &part.rotation, anchor.local)
}

/// A pose of `parts` parts that are finite and have rotations of length about 1.
fn check(pose: &[PartPose], parts: usize, n: usize) -> Result<(), MetricsError> {
    let fits = pose.len() == parts
        && pose
            .iter()
            .all(|part| part.position.iter().all(|v| v.is_finite()) && is_rotation(&part.rotation));
    if fits {
        Ok(())
    } else {
        Err(MetricsError::Reference {
            step: u32::try_from(n).unwrap_or(u32::MAX),
        })
    }
}
