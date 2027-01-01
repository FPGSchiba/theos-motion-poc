//! Writes synthetic inputs of `motion compare` that agree with each other, at the places where the
//! command looks for them.
//!
//! The unit tests of the command include this file too, so it holds only what they also need.

use std::fs::{self, File};
use std::path::Path;

use motion_compare::recordings::{FIXED_SCENES, Side, file_name};
use motion_formats::episode::EpisodeWriter;
use motion_formats::results::{self, Results};
use motion_metrics::Episode;

use super::episodes::episode;
use super::results::Files;

/// The folders of the recordings, as the command has them by default.
pub const P08: &str = "runs/p08-fixed-scenes";
pub const P10: &str = "runs/imitation-fixed-scenes";

/// Writes the results files and the recordings below `root`. Gives a judgement of the scenes that
/// is not written, and whose hashes are those of no recording.
pub fn write_inputs(root: &Path) -> Result<Option<Results>, Box<dyn std::error::Error>> {
    for folder in ["docs/results", P08, P10] {
        fs::create_dir_all(root.join(folder))?;
    }
    let files = Files::of_episodes();
    for (name, results) in [("r1", &files.r1), ("r2", &files.r2), ("r3", &files.r3)] {
        let path = root.join(format!("docs/results/{name}.json"));
        fs::write(path, results::save(results)?)?;
    }
    for scene in FIXED_SCENES {
        for (side, folder) in [(Side::P08, P08), (Side::P10, P10)] {
            let path = root.join(folder).join(file_name(scene));
            write_episode(&path, &episode(scene, side))?;
        }
    }
    Ok(files.look)
}

fn write_episode(path: &Path, episode: &Episode) -> Result<(), Box<dyn std::error::Error>> {
    let mut writer = EpisodeWriter::new(File::create_new(path)?, episode.header())?;
    for step in episode.steps() {
        writer.step(step)?;
    }
    writer.finish(episode.end().reason)?;
    Ok(())
}
