//! The scenes to measure, and how a scene differs from its file.

use std::io;
use std::path::{Path, PathBuf};

use motion_formats::scene::{self, Scene};

use super::{files_in, metadata, open, unreadable};
use crate::error::MeasureError;

/// The end of the name of a scene file.
const SCENE_ENDING: &str = ".scene.ron";

/// A scene and the file it is from.
#[derive(Debug)]
pub(super) struct SceneFile {
    pub path: PathBuf,
    pub scene: Scene,
}

impl SceneFile {
    fn load(path: PathBuf) -> Result<Self, MeasureError> {
        let text = io::read_to_string(open(&path)?).map_err(|e| unreadable(&path, e))?;
        match scene::load(&text) {
            Ok(scene) => Ok(Self { path, scene }),
            Err(error) => Err(MeasureError::Scene { path, error }),
        }
    }

    pub fn has_clips(&self) -> bool {
        self.scene.clips.as_ref().is_some_and(|c| !c.is_empty())
    }
}

/// The scenes of `arguments`, in their order: each is a scene file, whatever its name, or a folder
/// of scene files. There is at least one, and each has a name of its own.
pub(super) fn load(arguments: &[PathBuf]) -> Result<Vec<SceneFile>, MeasureError> {
    let mut scenes: Vec<SceneFile> = Vec::new();
    for argument in arguments {
        for path in scene_files(argument)? {
            let file = SceneFile::load(path)?;
            if let Some(first) = scenes.iter().find(|s| s.scene.name == file.scene.name) {
                return Err(MeasureError::SceneTwice {
                    scene: file.scene.name,
                    first: first.path.clone(),
                    second: file.path,
                });
            }
            scenes.push(file);
        }
    }
    if scenes.is_empty() {
        return Err(MeasureError::NoScene);
    }
    Ok(scenes)
}

/// The scene files `argument` stands for; at least one.
fn scene_files(argument: &Path) -> Result<Vec<PathBuf>, MeasureError> {
    if !metadata(argument)?.is_dir() {
        return Ok(vec![argument.to_path_buf()]);
    }
    let files = files_in(argument, SCENE_ENDING)?;
    if files.is_empty() {
        return Err(MeasureError::FolderWithoutScene {
            folder: argument.to_path_buf(),
        });
    }
    Ok(files.into_iter().map(|(_, path)| path).collect())
}

/// The keys in which the scene an episode ran differs from the one in its scene file, in the
/// order of the file. The seed and the helper may differ. No list and an empty one are the same.
///
/// Both values are taken apart without `..`, so a new key does not compile until it is compared
/// here.
pub(super) fn differences(ran: &Scene, file: &Scene) -> Vec<&'static str> {
    let Scene {
        format: _,
        version: _,
        name,
        body,
        ground,
        start,
        clips,
        shoves,
        helper: _,
        seed: _,
        steps,
    } = ran;
    let Scene {
        format: _,
        version: _,
        name: file_name,
        body: file_body,
        ground: file_ground,
        start: file_start,
        clips: file_clips,
        shoves: file_shoves,
        helper: _,
        seed: _,
        steps: file_steps,
    } = file;
    let clips_differ =
        clips.as_deref().unwrap_or_default() != file_clips.as_deref().unwrap_or_default();
    let shoves_differ =
        shoves.as_deref().unwrap_or_default() != file_shoves.as_deref().unwrap_or_default();
    [
        ("name", name != file_name),
        ("body", body != file_body),
        ("ground", ground != file_ground),
        ("start", start != file_start),
        ("clips", clips_differ),
        ("shoves", shoves_differ),
        ("steps", steps != file_steps),
    ]
    .into_iter()
    .filter_map(|(key, differs)| differs.then_some(key))
    .collect()
}
