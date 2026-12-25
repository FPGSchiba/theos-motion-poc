//! The option `--internal-pgs-iterations`, which `bench` and `sweep` share.

use clap::Args as ClapArgs;
use motion_formats::physics::PhysicsSettings;
use motion_sim::settings::standard;

/// Rapier's solver iterations, as an option of a command.
#[derive(Debug, Clone, Copy, ClapArgs)]
pub struct PgsIterations {
    /// Rapier's `num_internal_pgs_iterations`, at least 1; the standard settings without it.
    #[arg(long = "internal-pgs-iterations", value_parser = clap::value_parser!(u32).range(1..))]
    internal_pgs_iterations: Option<u32>,
}

impl PgsIterations {
    /// The standard physics settings, with the iterations of the option if it was given.
    pub fn settings(self) -> PhysicsSettings {
        PhysicsSettings {
            internal_pgs_iterations: self
                .internal_pgs_iterations
                .unwrap_or(standard().internal_pgs_iterations),
            ..standard()
        }
    }
}
