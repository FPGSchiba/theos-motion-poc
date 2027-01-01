//! The working folder of the tests of `motion eval strike`, and how they read a results file.

use std::fs;

use motion_formats::results::{Measure, Results};
use motion_tasks::strike::files::Files;
use motion_tasks::strike::settings::Settings;

use crate::ResultOf;

#[path = "../eval_shared/repo.rs"]
mod shared;

pub use shared::{Repo, number, single, stderr, succeeded, text};

impl Repo {
    /// A repository with everything the command reads and one commit.
    pub fn new() -> ResultOf<Self> {
        Self::of("strike")
    }

    /// The settings of the run and the files they name.
    pub fn task(&self) -> ResultOf<(Settings, Files)> {
        let config = fs::read_to_string(self.path("runs/strike/config.toml"))?;
        let settings = Settings::from_training_config(&config)?;
        let files = Files::load(&settings, self.root())?;
        Ok((settings, files))
    }
}

/// The values of a controller over all strikes, or those of a band of the notice, in the order of the
/// file.
pub fn group<'a>(results: &'a Results, controller: &str, notice: Option<&str>) -> Vec<&'a Measure> {
    let is_of =
        |m: &&Measure| text(m, "controller") == Some(controller) && text(m, "notice") == notice;
    results.values.iter().filter(is_of).collect()
}

/// The names, parts, bits and units of `values`, without the other conditions.
pub fn bits<'a>(
    values: impl IntoIterator<Item = &'a Measure>,
) -> Vec<(String, Option<String>, u64, String)> {
    let of = |m: &Measure| {
        let part = text(m, "part").map(str::to_owned);
        (m.name.clone(), part, m.value.to_bits(), m.unit.clone())
    };
    values.into_iter().map(of).collect()
}
