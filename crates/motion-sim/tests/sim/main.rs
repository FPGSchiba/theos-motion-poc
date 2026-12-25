//! Behaviour tests of `motion-sim`. One module per subject; `support` holds what they share.
//!
//! A new subject adds its own module here.

#![cfg(test)]

mod bench;
mod contacts;
mod determinism;
mod doll;
mod falls;
mod ground;
mod human;
mod motors;
mod poses;
mod run;
mod settings;
mod start;
mod support;
mod world;
