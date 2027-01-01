//! Behaviour tests of the tasks crate: the settings of the standing task (`settings`), the
//! randomised body (`randomise`), the observation terms (`observe`), the layout (`layout`), the
//! shove schedule (`shoves`), the control delay (`delay`), the reward terms (`reward`) and the
//! standing environment (`standing`, `standing_physics`).
//! The imitation settings, levels and files are tested in `imitation_settings`, `imitation_levels` and
//! `imitation_files`, the
//! clip as a reference, the layout and the observation in `imitation_reference`, `imitation_layout`
//! and `imitation_observe`, the reward and the lost rule in `imitation_reward` and `imitation_lost`.
//! The imitation environment is tested in `imitation` (its helpers, the conformance check and P08's
//! doll), `imitation_episode`, `imitation_stage` and `imitation_generated`.
//! The settings and files of the strike task are tested in `strike_settings` and `strike_files`, its
//! strikes in `strike_schedule`, what the policy sees and is paid in `strike_layout`, `strike_observe` and
//! `strike_reward`, its episodes in `strike_episode`, the strikes of R4 in `strike_generated`, and that
//! nothing gives a strike away in `strike_leak`.
//! What the environment asks of every task that follows clips is tested in `tracker`.
//! They need no motion data, but for `imitation_real` and some tests of the strike task, which are ignored
//! by default.

#![cfg(test)]

mod delay;
mod imitation;
mod imitation_costs;
mod imitation_episode;
mod imitation_files;
mod imitation_generated;
mod imitation_layout;
mod imitation_levels;
mod imitation_lost;
mod imitation_observe;
mod imitation_real;
mod imitation_reference;
mod imitation_reward;
mod imitation_settings;
mod imitation_stage;
mod layout;
mod observe;
mod randomise;
mod reward;
mod settings;
mod shoves;
mod standing;
mod standing_physics;
mod strike_episode;
mod strike_files;
mod strike_generated;
mod strike_layout;
mod strike_leak;
mod strike_observe;
mod strike_reward;
mod strike_schedule;
mod strike_settings;
#[path = "../../../motion-drive/tests/drive/synthetic.rs"]
#[expect(
    dead_code,
    reason = "the tests of the files use a part of the synthetic stand-ins"
)]
mod synthetic;
mod tracker;
