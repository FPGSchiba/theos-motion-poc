//! The imitation task: the doll learns to follow the walk clip.
//!
//! [`Imitation`] is the environment (spec §5.4), the [`Tracker`] of [`crate::tracking`] with the rules
//! of [`Task`], which add nothing to following the clip. A correction of 0 gives P08's doll bit for
//! bit. The same code trains (`reset`) and is judged ([`Imitation::reset_to`]). [`factory`] is what the
//! bridge registers and [`generated`] makes the scenes of R3.
//!
//! The modules hold what is read before any episode runs (the settings, the curriculum levels and
//! the two files a run depends on), the layout, and what a seed plays. What the doll is shown and paid
//! for is `tracking`'s and is only named here.

mod episode;
pub mod files;
mod generated;
pub mod layout;
pub mod levels;
pub mod settings;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::Arc;

use motion_env::{EnvError, Factory};

pub use crate::tracking::{Ending, corrected, lost, observe, reference, reward};
pub use episode::Task;
pub use generated::{GENERATED, GENERATED_SEED, generated};

use crate::TaskError;
use crate::tracking::Tracker;
use crate::tracking::environment::{env_error, factory_of};
use files::Files;
use settings::Request;

/// The imitation environment: a new world per episode, built from a seed or from a stage.
pub type Imitation = Tracker<Task>;

/// The factory the bridge registers: parses the settings JSON with its `curriculum` and reads the
/// body and the clip, relative to the working folder, once.
///
/// # Errors
/// [`EnvError`] naming the setting or file at fault.
pub fn factory(config: &str) -> Result<Factory, EnvError> {
    factory_at(config, Path::new(""))
}

/// Like [`factory`], with the files relative to `root` instead of the working folder.
///
/// # Errors
/// [`EnvError`] naming the setting or file at fault.
pub fn factory_at(config: &str, root: &Path) -> Result<Factory, EnvError> {
    read_task(config, root)
        .and_then(factory_of)
        .map_err(|e| env_error(&e))
}

fn read_task(config: &str, root: &Path) -> Result<Arc<Task>, TaskError> {
    let request = Request::from_json(config)?;
    let files = Files::load(&request.settings, root)?;
    Task::new(request.settings, request.level, files).map(Arc::new)
}
