//! Behaviour tests of the viewer: the ground tiles against Rapier's height field, the pictures
//! of an episode, and what the recorder writes to rerun.

#![cfg(test)]

mod episodes;
mod ground_rapier;
mod layout;
mod picture;
mod picture_failures;
mod rerun_looks;
mod rerun_recorder;
mod rows;
mod support;
