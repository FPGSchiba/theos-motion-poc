//! The evaluation loop of R3 (spec §5.8, item 5): the policy plays through the environment it was
//! trained in, P08's doll through `motion_drive::episode::run`, and both are measured the same way.

use motion_drive::Stage;
use motion_metrics::{Input, StrikeMode, Totals};
use motion_tasks::imitation::Task;
use motion_tasks::imitation::levels::Level;

use super::scenes::{Controller, Job};
use crate::commands::eval::tracked::{self, ToPlay};

// What only the tests need; they take the names of this file.
#[cfg(test)]
use {
    crate::commands::eval::play::HeaderParts,
    motion_drive::episode::{self, Setup},
    motion_env::Environment,
    motion_formats::conditions::Conditions,
    motion_policy::Policy,
    motion_tasks::imitation::Imitation,
    std::collections::BTreeMap,
    std::path::PathBuf,
    std::sync::Arc,
};

/// One episode that was played and measured; its steps are dropped.
#[derive(Debug, Clone)]
pub struct Played {
    /// What played it.
    pub controller: Controller,
    /// The name of its scene.
    pub scene: String,
    /// What the metrics add up.
    pub totals: Totals,
}

/// The policy and what every episode needs.
pub type Player = tracked::Player<Task, Level>;

impl ToPlay for Job {
    type Plan = ();

    fn controller(&self) -> &'static str {
        self.controller.name()
    }

    fn stage(&self) -> &Stage {
        &self.stage
    }

    fn plan(&self) -> Option<()> {
        (self.controller == Controller::Policy).then_some(())
    }
}

impl Player {
    /// Plays and measures `jobs` on a pool of `threads` threads; the results are in their order.
    ///
    /// # Errors
    /// Those of [`tracked::Player::measure_all`].
    pub fn play_all(&self, jobs: &[Job], threads: usize) -> anyhow::Result<Vec<Played>> {
        self.measure_all(jobs, threads, |job, episode, reference| {
            Ok(Played {
                controller: job.controller,
                scene: job.stage.scene.name.clone(),
                totals: Totals::of(&Input {
                    episode,
                    strikes: StrikeMode::Search,
                    reference,
                })?,
            })
        })
    }
}

#[cfg(test)]
mod tests;
