//! The pushes of a step (§5.4).

use motion_formats::body::Body;
use motion_formats::scene::Scene;
use motion_sim::Push;

use crate::DriveError;

/// One shove with its part looked up.
#[derive(Debug, Clone, Copy)]
struct Entry {
    part: usize,
    first: u32,
    steps: u32,
    force: [f32; 3],
}

impl Entry {
    /// Whether the shove pushes in `step`; it cannot overflow.
    fn covers(&self, step: u32) -> bool {
        step >= self.first && step - self.first < self.steps
    }
}

/// The shoves of a scene, with their parts looked up once.
#[derive(Debug, Clone, Default)]
pub struct Shoves {
    entries: Vec<Entry>,
}

impl Shoves {
    /// Looks up the part of every shove of `scene` in `body`.
    ///
    /// # Errors
    /// [`DriveError::ShovedPart`] for a shove of a part the body does not have.
    pub fn new(scene: &Scene, body: &Body) -> Result<Self, DriveError> {
        let entries = scene
            .shoves
            .iter()
            .flatten()
            .map(|shove| {
                let part = body
                    .parts
                    .iter()
                    .position(|p| p.name == shove.part)
                    .ok_or_else(|| DriveError::ShovedPart {
                        scene: scene.name.clone(),
                        part: shove.part.clone(),
                    })?;
                Ok(Entry {
                    part,
                    first: shove.start_step,
                    steps: shove.steps,
                    force: shove.force,
                })
            })
            .collect::<Result<_, DriveError>>()?;
        Ok(Self { entries })
    }

    /// The pushes of `step`, in the order of the scene; shoves that overlap are all given.
    pub fn in_step(&self, step: u32) -> impl Iterator<Item = Push> + '_ {
        self.entries
            .iter()
            .filter(move |entry| entry.covers(step))
            .map(|entry| Push {
                part: entry.part,
                force: entry.force,
            })
    }
}
