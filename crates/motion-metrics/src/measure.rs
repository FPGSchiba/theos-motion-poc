//! From files to the values of a results file (spec §7): reads scenes and episodes, groups the
//! episodes into points and measures them.
//!
//! The episodes with the same scene name and the same conditions are one point. Only one episode
//! is in memory at a time; of the others only the headers are kept. Nothing is written and nothing
//! is logged: what the caller should tell its user comes back as a [`Note`].

mod episodes;
mod points;
mod scenes;

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

use motion_formats::physics::PhysicsSettings;
use motion_formats::results::Measure;
use motion_formats::strike::Strikes;

use episodes::EpisodeFile;
use points::Points;
use scenes::SceneFile;

pub use crate::error::MeasureError;

/// What to measure.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// Scene files, and folders that stand for every `*.scene.ron` in them.
    pub scenes: &'a [PathBuf],
    /// The folder of the episodes, `*.episode.msgpack`.
    pub episodes: &'a Path,
    /// The commit of the measuring program.
    pub commit: &'a str,
    /// Whether to return a strike report per episode.
    pub reports: bool,
}

/// The values of the episodes and what a results file says about them.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    /// The physics settings all episodes ran with.
    pub physics: PhysicsSettings,
    /// The seeds of the measured episodes, sorted, each once.
    pub seeds: Vec<u64>,
    /// The values of every point: in the order of the scenes, then of each point's first episode.
    pub values: Vec<Measure>,
    /// When asked for, a strike report for every episode that is not broken, with its file name
    /// `<name>.strikes.json`.
    pub reports: Vec<(String, Strikes)>,
    /// What the user should know.
    pub notes: Vec<Note>,
}

/// Something that was left out and is no error. Its text is a line for a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// An episode is of a scene that was not given.
    EpisodeSkipped {
        /// The name of the episode file.
        file: String,
        /// The name of its scene.
        scene: String,
    },
    /// The strikes of the episodes of a scene were not searched, since a striker of their body has
    /// no limb.
    StrikesSkipped {
        /// The name of the scene.
        scene: String,
        /// The name of the striker.
        part: String,
    },
    /// A scene has clips, and clips are not read yet.
    NoReference,
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EpisodeSkipped { file, scene } => write!(
                f,
                "the episode `{file}` is left out: its scene `{scene}` is not in the list"
            ),
            Self::StrikesSkipped { scene, part } => write!(
                f,
                "episodes of the scene `{scene}` have no strike values: the striker `{part}` is \
                 the chest or the pelvis, so it has no limb"
            ),
            Self::NoReference => f.write_str(
                "`joint_error` and `pelvis_drift` are left out: the clips of the scenes are not \
                 read yet",
            ),
        }
    }
}

/// Measures the episodes of a list of scenes.
///
/// # Errors
/// A [`MeasureError`] for a file that cannot be read, a scene without an episode, and episodes
/// that do not fit their scene file or each other. Then nothing is returned.
pub fn run(request: &Request<'_>) -> Result<Measurement, MeasureError> {
    let scenes = scenes::load(request.scenes)?;
    let mut collected = Collected::default();
    for (name, path) in files_in(request.episodes, EPISODE_ENDING)? {
        collected = collected.with(request, &scenes, EpisodeFile::open(name, &path)?)?;
    }
    collected.finish(request, &scenes)
}

/// The end of the name of an episode file.
const EPISODE_ENDING: &str = ".episode.msgpack";

/// What the episodes read so far gave.
#[derive(Debug, Default)]
struct Collected {
    points: Points,
    reports: Vec<(String, Strikes)>,
    notes: Vec<Note>,
}

impl Collected {
    /// This and the episode in `file`, or a note when it is of no scene in `scenes`.
    fn with(
        self,
        request: &Request<'_>,
        scenes: &[SceneFile],
        file: EpisodeFile,
    ) -> Result<Self, MeasureError> {
        let mut notes = self.notes;
        let name = &file.header().scene.name;
        let Some(place) = scenes.iter().position(|s| s.scene.name == *name) else {
            notes.push(Note::EpisodeSkipped {
                file: file.name().to_owned(),
                scene: name.clone(),
            });
            return Ok(Self { notes, ..self });
        };
        file.check(&scenes[place])?;
        self.points.check(place, file.name(), file.header())?;
        let limbless = file.striker_without_limb(request.reports)?;
        if let Some(part) = &limbless {
            let note = Note::StrikesSkipped {
                scene: name.clone(),
                part: part.clone(),
            };
            let is_noted =
                |n: &Note| matches!(n, Note::StrikesSkipped { scene, .. } if scene == name);
            if !notes.iter().any(is_noted) {
                notes.push(note);
            }
        }
        let read = file.read(limbless.is_none(), request.reports)?;
        let mut reports = self.reports;
        reports.extend(read.report);
        Ok(Self {
            points: self.points.with(place, read.run, read.totals),
            reports,
            notes,
        })
    }

    fn finish(
        self,
        request: &Request<'_>,
        scenes: &[SceneFile],
    ) -> Result<Measurement, MeasureError> {
        for (place, file) in scenes.iter().enumerate() {
            if !self.points.has_scene(place) {
                return Err(MeasureError::SceneWithoutEpisode {
                    scene: file.scene.name.clone(),
                    folder: request.episodes.to_path_buf(),
                });
            }
        }
        let first = self.points.first_run().ok_or(MeasureError::NoScene)?;
        let mut notes = self.notes;
        if scenes.iter().any(SceneFile::has_clips) {
            notes.push(Note::NoReference);
        }
        Ok(Measurement {
            physics: first.header.physics.clone(),
            seeds: self.points.seeds(),
            values: self.points.values(request.commit)?,
            reports: self.reports,
            notes,
        })
    }
}

/// The files of `folder` itself whose names end with `ending`, with their names and in the order
/// of these. A link counts as what it leads to.
fn files_in(folder: &Path, ending: &str) -> Result<Vec<(String, PathBuf)>, MeasureError> {
    let has_ending = |name: &OsStr| name.to_string_lossy().ends_with(ending);
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| unreadable(folder, e))? {
        let entry = entry.map_err(|e| unreadable(folder, e))?;
        let (name, path) = (entry.file_name(), entry.path());
        if !has_ending(&name) || !metadata(&path)?.is_file() {
            continue;
        }
        match name.into_string() {
            Ok(name) => files.push((name, path)),
            Err(_) => return Err(MeasureError::NameNotText { path }),
        }
    }
    files.sort();
    Ok(files)
}

fn metadata(path: &Path) -> Result<fs::Metadata, MeasureError> {
    fs::metadata(path).map_err(|e| unreadable(path, e))
}

fn open(path: &Path) -> Result<BufReader<File>, MeasureError> {
    let file = File::open(path).map_err(|e| unreadable(path, e))?;
    Ok(BufReader::new(file))
}

fn unreadable(path: &Path, error: io::Error) -> MeasureError {
    MeasureError::Io {
        path: path.to_path_buf(),
        error,
    }
}
