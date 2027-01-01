//! The strike task: the doll walks with its fists in guard and learns to hit a target at a time.
//!
//! [`StrikeEnv`] is the environment, the [`Tracker`] of [`crate::tracking`] with the rules of [`Task`]. A
//! correction of 0 gives P08's doll on the same scene bit for bit. The same code trains (`reset`) and is
//! judged ([`StrikeEnv::reset_to_plan`]). [`factory`] is what the bridge registers and [`generated`] makes
//! the strikes of R4.
//!
//! The modules hold what is read before any episode runs: the settings with the levels of the
//! curriculum, and the files a run depends on; the strikes of an episode; what the policy is told of them
//! and paid for them; and what a seed plays.

mod episode;
pub mod files;
mod generated;
pub mod layout;
pub mod observe;
pub mod reward;
mod scene;
pub mod schedule;
pub mod settings;

use std::path::Path;
use std::sync::Arc;

use motion_env::{EnvError, Factory};

pub use episode::Task;
pub use generated::{GENERATED, GENERATED_SEED, Generated, generated};

use crate::TaskError;
use crate::tracking::Tracker;
use crate::tracking::environment::{env_error, factory_of};
use files::Files;
use settings::Request;

/// The strike environment: a new world per episode, built from a seed or from a stage and its strikes.
pub type StrikeEnv = Tracker<Task>;

/// The factory the bridge registers: parses the settings JSON with its `curriculum` and reads the body
/// and the clips, relative to the working folder, once.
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
