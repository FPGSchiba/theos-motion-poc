//! Behaviour tests of the tasks crate: the settings of the standing task (`settings`), the
//! randomised body (`randomise`), the observation terms (`observe`), the layout (`layout`), the
//! shove schedule (`shoves`), the control delay (`delay`), the reward terms (`reward`) and the
//! standing environment (`standing`, `standing_physics`).
//! They need no motion data.

#![cfg(test)]

mod delay;
mod layout;
mod observe;
mod randomise;
mod reward;
mod settings;
mod shoves;
mod standing;
mod standing_physics;
