//! Behaviour tests of the viewer: the ground tiles against Rapier's height field, the pictures
//! of an episode, what the recorder writes to rerun, and the replay of episode files.

#![cfg(test)]

mod episodes;
mod ground_rapier;
mod layout;
mod picture;
mod picture_failures;
mod replay;
mod rerun_looks;
mod rerun_recorder;
mod rows;
mod support;
mod version;
