//! Behaviour tests of the tasks crate: the settings of the standing task (`settings`), the
//! randomised body (`randomise`), the shove schedule (`shoves`) and the control delay (`delay`).
//! They need no motion data.

#![cfg(test)]

mod delay;
mod randomise;
mod settings;
mod shoves;
