//! The working folder of the tests of `motion eval imitation`, and how they read a results file.

use std::fs;
use std::path::PathBuf;

use motion_formats::results::{Measure, Results};
use motion_formats::scene::{self, Scene};

use crate::{FIXED, ResultOf};

#[path = "../eval_shared/repo.rs"]
mod shared;

pub use shared::{Repo, number, single, stderr, succeeded, text};

impl Repo {
    /// A repository with everything the command reads and one commit.
    pub fn new() -> ResultOf<Self> {
        Self::of("imitation")
    }

    /// [`Repo::new`] with scenes of 2 s, whose shoves are one at 1 s. The generated scenes are as
    /// long as the one they are made from, and have no shove that early.
    pub fn short() -> ResultOf<Self> {
        let repo = Self::new()?;
        for name in FIXED {
            let mut scene = repo.scene(name)?;
            scene.steps = 120;
            if let Some(shoves) = &mut scene.shoves {
                shoves.truncate(1);
                shoves[0].start_step = 60;
            }
            for clip in scene.clips.iter_mut().flatten().skip(1) {
                clip.start_step = 30;
            }
            fs::write(repo.scene_file(name), scene::save(&scene)?)?;
        }
        Ok(repo)
    }

    pub fn scene_file(&self, name: &str) -> PathBuf {
        self.path(&format!("scenes/{name}.scene.ron"))
    }

    pub fn scene(&self, name: &str) -> ResultOf<Scene> {
        Ok(scene::load(&fs::read_to_string(self.scene_file(name))?)?)
    }
}

/// The values of a controller and a group, in the order of the file.
pub fn group<'a>(results: &'a Results, controller: &str, scenes: &str) -> Vec<&'a Measure> {
    let is_of = |m: &&Measure| {
        text(m, "controller") == Some(controller) && text(m, "scenes") == Some(scenes)
    };
    results.values.iter().filter(is_of).collect()
}
