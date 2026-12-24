//! The painter: an episode header and its steps, turned into pictures (§6.2, §6.3).

use motion_formats::angles::rotation_from_angles;
use motion_formats::body::Body;
use motion_formats::episode::{ContactOther, Header, PartState, Step, Target};
use motion_formats::kinematics::{KinematicsError, part_poses};

use super::arrows::{Arrow, Scale};
use super::notes::{Kind, Notes};
use super::{GroundTiles, Pose, Tile};
use crate::error::ViewerError;

/// Everything to be seen at one moment of an episode.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// The time shown: `(n + 1) / steps_per_second` for step `n`, 0 for the start.
    pub seconds: f64,
    /// The number of the step; -1 for the start.
    pub step: i64,
    /// The body, one pose per part in the order of the body; `None` is not shown.
    pub body: Vec<Option<Pose>>,
    /// The pose the motor targets ask for, as `body`; none at the start.
    pub ghost: Vec<Option<Pose>>,
    /// The helper force, none for a force of 0 or one that is not finite.
    pub helper: Option<Arrow>,
    /// The contacts: from the point, along the normal.
    pub contacts: Vec<Arrow>,
    /// The upward helper force over the weight of the body; none without gravity.
    pub helper_share: Option<f64>,
    /// The point the views follow: the pelvis's x and z at height 0; none while not finite.
    pub follow: Option<[f32; 3]>,
    /// The ground tiles that come near for the first time.
    pub tiles: Vec<Tile>,
    /// What is not shown and why, for the text log; each thing once.
    pub notes: Vec<String>,
}

/// Turns the steps of an episode into pictures, one after the other.
#[derive(Debug)]
pub struct Painter {
    body: Body,
    pelvis: usize,
    start: Vec<PartState>,
    scale: Scale,
    steps_per_second: f64,
    tiles: GroundTiles,
    notes: Notes,
}

impl Painter {
    /// A painter for the episode of `header`.
    ///
    /// # Errors
    /// [`ViewerError::Format`] when the header breaks a rule, and [`ViewerError::Kinematics`] when
    /// the body has no pelvis.
    pub fn new(header: &Header) -> Result<Self, ViewerError> {
        header.validate()?;
        let pelvis = header.body.pelvis().ok_or(KinematicsError::NotATree)?;
        Ok(Self {
            body: header.body.clone(),
            pelvis,
            start: header.start.clone(),
            scale: Scale::new(&header.body, &header.physics),
            steps_per_second: f64::from(header.physics.steps_per_second),
            tiles: GroundTiles::new(&header.scene.ground)?,
            notes: Notes::default(),
        })
    }

    /// The picture before step 0: time 0, step -1, no ghost and no arrows.
    pub fn start(&mut self) -> Picture {
        let start = self.start.clone();
        let (body, follow, tiles) = self.scene(-1, &start);
        Picture {
            seconds: 0.0,
            step: -1,
            body,
            ghost: vec![None; self.body.parts.len()],
            helper: None,
            contacts: Vec::new(),
            helper_share: None,
            follow,
            tiles,
            notes: self.notes.take(),
        }
    }

    /// The picture at the end of `step`.
    ///
    /// # Errors
    /// [`ViewerError::StepDoesNotFit`] when the step has other numbers of parts or targets than
    /// the body, or a contact names a part the body does not have. [`ViewerError::Kinematics`] when
    /// the parts of the ghost cannot be placed.
    pub fn step(&mut self, step: &Step) -> Result<Picture, ViewerError> {
        self.check_fit(step)?;
        let number = i64::from(step.step);
        let (body, follow, tiles) = self.scene(number, &step.parts);
        let ghost = self.ghost(number, &step.parts, &step.targets)?;
        let helper = self.helper(number, &step.parts, step);
        let contacts = self.contacts(number, step);
        let helper_share = self.helper_share(number, step);
        Ok(Picture {
            seconds: (f64::from(step.step) + 1.0) / self.steps_per_second,
            step: number,
            body,
            ghost,
            helper,
            contacts,
            helper_share,
            follow,
            tiles,
            notes: self.notes.take(),
        })
    }

    fn check_fit(&self, step: &Step) -> Result<(), ViewerError> {
        let part_exists =
            |index: u32| usize::try_from(index).is_ok_and(|index| index < self.body.parts.len());
        let contacts_fit = step.contacts.iter().all(|contact| {
            part_exists(contact.part)
                && match contact.other {
                    ContactOther::Ground => true,
                    ContactOther::Part(other) => part_exists(other),
                }
        });
        if step.parts.len() == self.body.parts.len()
            && step.targets.len() == self.body.axis_count()
            && contacts_fit
        {
            Ok(())
        } else {
            Err(ViewerError::StepDoesNotFit { step: step.step })
        }
    }

    /// The body, the point to follow and the ground tiles that come near.
    fn scene(
        &mut self,
        step: i64,
        parts: &[PartState],
    ) -> (Vec<Option<Pose>>, Option<[f32; 3]>, Vec<Tile>) {
        let mut body = Vec::with_capacity(parts.len());
        for (index, (part, state)) in self.body.parts.iter().zip(parts).enumerate() {
            let pose = Pose::drawable(state.position, state.rotation);
            if pose.is_none() {
                self.notes.not_finite(Kind::Body, index, &part.name, step);
            }
            body.push(pose);
        }
        let Some(pelvis) = parts.get(self.pelvis) else {
            return (body, None, Vec::new());
        };
        let [x, _, z] = pelvis.position;
        let tiles = self.tiles.near(x, z);
        let follow = (x.is_finite() && z.is_finite()).then_some([x, 0.0, z]);
        (body, follow, tiles)
    }

    /// The parts as the targets of the step place them, from the recorded pelvis.
    fn ghost(
        &mut self,
        step: i64,
        parts: &[PartState],
        targets: &[Target],
    ) -> Result<Vec<Option<Pose>>, ViewerError> {
        let does_not_fit = || ViewerError::StepDoesNotFit {
            step: u32::try_from(step).unwrap_or(u32::MAX),
        };
        let root = parts.get(self.pelvis).ok_or_else(does_not_fit)?;
        // A pelvis that cannot be drawn gives no ghost, also a rotation of length 0.
        let rotation = if Pose::drawable(root.position, root.rotation).is_some() {
            root.rotation
        } else {
            [f32::NAN; 4]
        };
        let mut rotations = Vec::with_capacity(self.body.joints.len());
        let mut first = 0;
        for joint in &self.body.joints {
            let end = first + joint.axes.len();
            let slice = targets.get(first..end).ok_or_else(does_not_fit)?;
            let angles: Vec<f32> = slice.iter().map(|target| target.angle).collect();
            rotations.push(rotation_from_angles(&angles, joint));
            first = end;
        }
        let poses = part_poses(&self.body, root.position, rotation, &rotations)?;
        let mut ghost = Vec::with_capacity(poses.len());
        for (index, (part, pose)) in self.body.parts.iter().zip(&poses).enumerate() {
            let pose = Pose::drawable(pose.position, pose.rotation);
            if pose.is_none() {
                self.notes.not_finite(Kind::Ghost, index, &part.name, step);
            }
            ghost.push(pose);
        }
        Ok(ghost)
    }

    fn helper(&mut self, step: i64, parts: &[PartState], record: &Step) -> Option<Arrow> {
        let pelvis = parts.get(self.pelvis)?;
        if let Ok(arrow) = self.scale.helper(pelvis.position, record.helper.force) {
            arrow
        } else {
            let name = name_of(&self.body, self.pelvis);
            self.notes
                .not_finite(Kind::HelperForce, self.pelvis, name, step);
            None
        }
    }

    fn contacts(&mut self, step: i64, record: &Step) -> Vec<Arrow> {
        let mut arrows = Vec::with_capacity(record.contacts.len());
        for contact in &record.contacts {
            let Some(index) = usize::try_from(contact.part).ok() else {
                continue;
            };
            let arrow = self
                .scale
                .contact(contact.point, contact.normal, contact.impulse);
            if let Ok(arrow) = arrow {
                arrows.push(arrow);
            } else {
                let name = name_of(&self.body, index);
                self.notes.not_finite(Kind::Contacts, index, name, step);
            }
        }
        arrows
    }

    fn helper_share(&mut self, step: i64, record: &Step) -> Option<f64> {
        if let Ok(share) = self.scale.helper_share(record.helper.force[1])? {
            Some(share)
        } else {
            let name = name_of(&self.body, self.pelvis);
            self.notes
                .not_finite(Kind::HelperShare, self.pelvis, name, step);
            None
        }
    }
}

/// The name of the part at `index`.
fn name_of(body: &Body, index: usize) -> &str {
    body.parts.get(index).map_or("", |part| part.name.as_str())
}
