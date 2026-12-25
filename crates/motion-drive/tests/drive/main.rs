//! Behaviour tests of the drive crate: loading a stage (`stage`), the walk (`walk`) and a clip over
//! it (`layers`, `layer_bodies`, `layer_times`). Every clip and scene is synthetic and built in code
//! (`synthetic`, `stages`); no motion data is needed.

#![cfg(test)]

mod helper;
mod layer_bodies;
mod layer_times;
mod layers;
mod shoves;
mod stage;
mod stages;
mod synthetic;
mod walk;
