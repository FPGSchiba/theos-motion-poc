//! Behaviour tests of the tasks crate: the settings of the standing task (`settings`), the
//! randomised body (`randomise`), the observation terms (`observe`), the layout (`layout`), the
//! shove schedule (`shoves`) and the control delay (`delay`).
//! They need no motion data.

#![cfg(test)]

mod delay;
mod layout;
mod observe;
mod randomise;
mod settings;
mod shoves;
