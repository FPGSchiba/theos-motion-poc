//! The two sides of the comparison: their options, results files and recordings, read and checked.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use motion_compare::recordings::{FIXED_SCENES, Pair, Recording, Side, check_pair, file_name};
use motion_compare::{Sides, Source};
use motion_drive::clips::sha256_hex;
use motion_formats::episode::EpisodeReader;
use motion_formats::results;
use motion_metrics::Episode;
use motion_viewer::replay::Titled;

/// Where the results and the recordings of the two sides are.
#[derive(Debug, clap::Args)]
pub struct SideArgs {
    /// The results file of R1: P08, no learning.
    #[arg(long, value_name = "FILE", default_value = "docs/results/r1.json")]
    r1: PathBuf,
    /// The results file of R3: P10, learned.
    #[arg(long, value_name = "FILE", default_value = "docs/results/r3.json")]
    r3: PathBuf,
    /// The folder with P08's recordings of the ten fixed scenes (`<scene>.episode.msgpack`).
    #[arg(long, value_name = "FOLDER", default_value = "runs/p08-fixed-scenes")]
    p08: PathBuf,
    /// The folder with P10's recordings of the ten fixed scenes.
    #[arg(
        long,
        value_name = "FOLDER",
        default_value = "runs/imitation-fixed-scenes"
    )]
    p10: PathBuf,
}

/// A fixed scene whose two recordings were checked.
#[derive(Debug)]
pub struct Scene {
    /// What is known of the two recordings.
    pub pair: Pair,
    /// P08's recording.
    pub p08: PathBuf,
    /// P10's recording.
    pub p10: PathBuf,
}

impl SideArgs {
    /// Reads and checks both results files and all recordings.
    ///
    /// Only one pair of recordings is in memory at a time.
    ///
    /// # Errors
    /// A file that is missing, cut off or not of its kind, and files that do not belong together.
    pub fn load(&self) -> anyhow::Result<(Sides, Vec<Scene>)> {
        let sides = Sides::new(source(&self.r1)?, source(&self.r3)?)?;
        let scenes = FIXED_SCENES
            .into_iter()
            .map(|scene| self.scene(&sides, scene))
            .collect::<anyhow::Result<_>>()?;
        Ok((sides, scenes))
    }

    fn scene(&self, sides: &Sides, scene: &'static str) -> anyhow::Result<Scene> {
        let name = file_name(scene);
        let (p08, p10) = (self.p08.join(&name), self.p10.join(&name));
        let pair = check_pair(sides, scene, &recording(&p08)?, &recording(&p10)?)?;
        Ok(Scene { pair, p08, p10 })
    }
}

impl Scene {
    /// The two recordings with the names of their views, P08 first.
    ///
    /// They are read again when they are shown, so call this right before: it checks that they are
    /// still the ones that were checked.
    ///
    /// # Errors
    /// A recording that changed since then or cannot be read.
    pub fn titled(&self) -> anyhow::Result<[Titled; 2]> {
        let titled = |path: &Path, side: Side| {
            if sha256_hex(&read(path)?) != self.pair.sha256(side) {
                bail!("{} changed since it was checked", path.display());
            }
            Ok(Titled::new(path, side.title()))
        };
        Ok([titled(&self.p08, Side::P08)?, titled(&self.p10, Side::P10)?])
    }
}

/// Reads the results file at `path`, which the source names as it is given.
///
/// # Errors
/// A file that cannot be read or is no results file.
pub fn source(path: &Path) -> anyhow::Result<Source> {
    let bytes = read(path)?;
    let text = str::from_utf8(&bytes).with_context(|| path.display().to_string())?;
    let results = results::load(text).with_context(|| path.display().to_string())?;
    Ok(Source {
        file: path.display().to_string(),
        sha256: sha256_hex(&bytes),
        results,
    })
}

/// Reads the whole recording at `path`.
fn recording(path: &Path) -> anyhow::Result<Recording> {
    let bytes = read(path)?;
    let episode = EpisodeReader::new(bytes.as_slice())
        .and_then(Episode::read)
        .with_context(|| path.display().to_string())?;
    Ok(Recording {
        file: path.display().to_string(),
        sha256: sha256_hex(&bytes),
        episode,
    })
}

/// The bytes of a file, read once, so that the hash is that of what was checked.
fn read(path: &Path) -> anyhow::Result<Vec<u8>> {
    fs::read(path).with_context(|| format!("cannot read {}", path.display()))
}
