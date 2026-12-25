//! A scene with its body and clips loaded.

use std::io::ErrorKind;
use std::path::Path;

use motion_formats::body::{self, Body};
use motion_formats::scene::{self, Scene};

use crate::clips::{self, LoadedClip, below};
use crate::error::DriveError;

/// A scene, the body it names and its clips. Everything that runs a scene takes a `Stage`, so
/// nothing but loading reads files.
#[derive(Debug, Clone)]
pub struct Stage {
    /// The scene.
    pub scene: Scene,
    /// The body the scene names.
    pub body: Body,
    /// The clips of the scene, in its order.
    pub clips: Vec<LoadedClip>,
}

impl Stage {
    /// Reads `scene_file`, the body it names and its clips. The body is below `root`, the clips
    /// below `data`.
    ///
    /// # Errors
    /// A [`DriveError`] naming the file that is missing, unreadable or invalid.
    pub fn load(scene_file: &Path, root: &Path, data: &Path) -> Result<Self, DriveError> {
        let text = std::fs::read_to_string(scene_file).map_err(|source| DriveError::SceneRead {
            path: scene_file.to_path_buf(),
            source,
        })?;
        let scene = scene::load(&text).map_err(|source| DriveError::Scene {
            path: scene_file.to_path_buf(),
            source,
        })?;
        Self::of_scene(scene, root, data)
    }

    /// The stage of a scene that is already in memory.
    ///
    /// # Errors
    /// As [`Stage::load`], and [`DriveError::SceneBody`] for a shove on a part the body lacks.
    pub fn of_scene(scene: Scene, root: &Path, data: &Path) -> Result<Self, DriveError> {
        let body = load_body(&scene, root)?;
        scene::check_with_body(&scene, &body).map_err(|source| DriveError::SceneBody {
            scene: scene.name.clone(),
            source,
        })?;
        let clips = clips::load(&scene, &body, data)?;
        Ok(Self { scene, body, clips })
    }
}

fn load_body(scene: &Scene, root: &Path) -> Result<Body, DriveError> {
    let path = below(root, &scene.body);
    let text = std::fs::read_to_string(&path).map_err(|source| match source.kind() {
        ErrorKind::NotFound => DriveError::BodyMissing { path: path.clone() },
        _ => DriveError::BodyRead {
            path: path.clone(),
            source,
        },
    })?;
    body::load(&text).map_err(|source| DriveError::Body { path, source })
}
