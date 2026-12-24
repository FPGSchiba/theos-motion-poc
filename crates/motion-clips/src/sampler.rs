//! The clip sampler: target angles and angular velocities for any time (§5.3 of the P03 spec).

use glam::{DQuat, DVec3};
use motion_formats::body::{self, Body};
use motion_formats::clip::{self, Clip};

use crate::curve::{PositionCurve, RotationCurve};
use crate::cycle::Cycle;
use crate::error::ClipError;
use crate::pose::{ExactJoint, ExactPose, ExactRoot, Pose};
use crate::rotation::{quat, vec3};

/// How far past the end of a clip that is not cyclic a time still has the last frame, in s.
const END_TOLERANCE: f64 = 1e-6;

/// One joint of the body: its frame and the curve of its track; no curve is the identity.
#[derive(Debug, Clone)]
struct JointCurve {
    frame: DQuat,
    curve: Option<RotationCurve>,
}

/// A retargeted clip ready to be sampled at any time. It does not change, so it can be shared.
#[derive(Debug, Clone)]
pub struct ClipSampler {
    intervals: usize,
    step: f64,
    duration: f64,
    cycle: Option<Cycle>,
    position: PositionCurve,
    rotation: RotationCurve,
    joints: Vec<JointCurve>,
}

impl ClipSampler {
    /// Checks that `clip` is a valid clip retargeted to `body`, and prepares its curves.
    ///
    /// # Errors
    /// [`ClipError::Format`] when the clip or the body is not valid or the clip does not fit.
    pub fn new(clip: &Clip, body: &Body) -> Result<Self, ClipError> {
        body::validate(body)?;
        clip::validate(clip)?;
        clip::check_with_body(clip, body)?;
        let step = 1.0 / f64::from(clip.rate);
        let frames = clip.frames();
        let looped = clip.cyclic;
        let intervals = frames - 1;
        let first = (vec3(clip.root.positions[0]), quat(clip.root.rotations[0]));
        let last = (
            vec3(clip.root.positions[intervals]),
            quat(clip.root.rotations[intervals]),
        );
        let cycle = looped.then(|| Cycle::between(first, last));
        let (position, rotation) = root_curves(clip, cycle, step);
        let joints = body
            .joints
            .iter()
            .map(|joint| JointCurve {
                frame: joint.frame.map_or(DQuat::IDENTITY, quat),
                curve: clip
                    .joints
                    .iter()
                    .find(|track| track.joint == joint.child)
                    .map(|track| joint_curve(&track.rotations, looped, step)),
            })
            .collect();
        Ok(Self {
            intervals,
            step,
            duration: duration_of(intervals, step),
            cycle,
            position,
            rotation,
            joints,
        })
    }

    /// How long the clip lasts, in s.
    #[must_use]
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Whether the clip wraps and goes on.
    #[must_use]
    pub fn is_cyclic(&self) -> bool {
        self.cycle.is_some()
    }

    /// The pose at `seconds`: `None` for NaN, before 0, and past the end of a clip that is not
    /// cyclic (1 µs of tolerance, then the last frame).
    #[must_use]
    pub fn sample(&self, seconds: f64) -> Option<Pose> {
        self.sample_exact(seconds).as_ref().map(Pose::from)
    }

    /// The pose at `seconds`, held where [`ClipSampler::sample`] gives none: that of the nearest
    /// end, with every velocity 0. NaN counts as the start.
    #[must_use]
    pub fn sample_held(&self, seconds: f64) -> Pose {
        Pose::from(&self.sample_held_exact(seconds))
    }

    /// [`ClipSampler::sample`] in `f64`.
    #[must_use]
    pub fn sample_exact(&self, seconds: f64) -> Option<ExactPose> {
        let (cycles, interval, u) = self.locate(seconds)?;
        let (position, velocity) = self.position.eval(interval, u);
        let (rotation, body_velocity) = self.rotation.eval(interval, u);
        let local = ExactRoot {
            position,
            rotation: rotation.normalize(),
            velocity,
            angular_velocity: rotation * body_velocity,
        };
        let root = match self.cycle {
            Some(cycle) if cycles > 0.0 => cycle.after(cycles, local),
            _ => local,
        };
        let joints = self
            .joints
            .iter()
            .map(|joint| joint.eval(interval, u))
            .collect();
        Some(ExactPose { root, joints })
    }

    /// [`ClipSampler::sample_held`] in `f64`.
    #[must_use]
    pub fn sample_held_exact(&self, seconds: f64) -> ExactPose {
        self.sample_exact(seconds).unwrap_or_else(|| {
            let end = if seconds > 0.0 { self.duration } else { 0.0 };
            // The ends always have a pose: 0 is inside, and the end gets the tolerance.
            self.sample_exact(end)
                .map_or_else(|| self.rest_pose(), |pose| pose.at_rest())
        })
    }

    /// The pose of frame 0 at rest; only the fall-back of a clip with no pose at its ends.
    fn rest_pose(&self) -> ExactPose {
        let (position, _) = self.position.eval(0, 0.0);
        let (rotation, _) = self.rotation.eval(0, 0.0);
        ExactPose {
            root: ExactRoot {
                position,
                rotation,
                velocity: DVec3::ZERO,
                angular_velocity: DVec3::ZERO,
            },
            joints: self.joints.iter().map(|j| j.eval(0, 0.0)).collect(),
        }
        .at_rest()
    }

    /// The cycle, the interval within it and `u` for a time; `None` where there is no pose.
    fn locate(&self, seconds: f64) -> Option<(f64, usize, f64)> {
        if seconds.is_nan() || seconds < 0.0 {
            return None;
        }
        let (cycles, within) = if self.cycle.is_some() {
            let cycles = libm::floor(seconds / self.duration);
            (cycles, (seconds - cycles * self.duration).max(0.0))
        } else if seconds > self.duration + END_TOLERANCE {
            return None;
        } else {
            (0.0, seconds)
        };
        let (interval, u) = interval_of(within.min(self.duration) / self.step, self.intervals);
        Some((cycles, interval, u))
    }
}

impl JointCurve {
    fn eval(&self, interval: usize, u: f64) -> ExactJoint {
        match &self.curve {
            None => ExactJoint {
                rotation: DQuat::IDENTITY,
                angular_velocity: DVec3::ZERO,
            },
            Some(curve) => {
                let (rotation, own) = curve.eval(interval, u);
                ExactJoint {
                    rotation: rotation.normalize(),
                    angular_velocity: self.frame.inverse() * (rotation * own),
                }
            }
        }
    }
}

/// The curves of the root. A cyclic clip gets its first frame moved by one cycle as the closing
/// frame, and the frame before the first is the last one moved back.
fn root_curves(clip: &Clip, cycle: Option<Cycle>, step: f64) -> (PositionCurve, RotationCurve) {
    let intervals = clip.frames() - 1;
    let mut points: Vec<DVec3> = clip.root.positions.iter().copied().map(vec3).collect();
    let mut rotations: Vec<DQuat> = clip.root.rotations.iter().copied().map(quat).collect();
    let Some(cycle) = cycle else {
        let velocities = PositionCurve::velocities(&points, None, step);
        return (
            PositionCurve::new(points, velocities, step),
            RotationCurve::new(rotations, false, step),
        );
    };
    let before = cycle.previous_position(points[intervals - 1]);
    points[intervals] = cycle.next_position(points[0]);
    rotations[intervals] = cycle.next_rotation(rotations[0]);
    let mut velocities = PositionCurve::velocities(&points, Some(before), step);
    velocities[intervals] = cycle.next_vector(velocities[0]);
    (
        PositionCurve::new(points, velocities, step),
        RotationCurve::new(rotations, true, step),
    )
}

/// The curve of a joint; a cyclic one has its first frame as the closing frame.
fn joint_curve(rotations: &[[f32; 4]], looped: bool, step: f64) -> RotationCurve {
    let mut knots: Vec<DQuat> = rotations.iter().copied().map(quat).collect();
    if looped {
        let closing = knots.len() - 1;
        knots[closing] = knots[0];
    }
    RotationCurve::new(knots, looped, step)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a clip has far fewer than 2^52 frames, which f64 holds exactly"
)]
fn duration_of(intervals: usize, step: f64) -> f64 {
    intervals as f64 * step
}

/// The interval and `u` of a position `x` in frames.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "x is not negative and below the frame count, which f64 holds exactly"
)]
fn interval_of(x: f64, intervals: usize) -> (usize, f64) {
    let interval = (libm::floor(x) as usize).min(intervals - 1);
    (interval, (x - interval as f64).clamp(0.0, 1.0))
}
