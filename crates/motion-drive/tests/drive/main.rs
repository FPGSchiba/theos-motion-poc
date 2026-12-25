//! Behaviour tests of the drive crate: loading a stage (`stage`), the walk (`walk`) and a clip over
//! it (`layers`, `layer_bodies`, `layer_times`), the helper (`helper`), the shoves (`shoves`), the
//! controls of a step (`driver`), a whole run (`episode`) the doll in it (`physics`) and the plan of a sweep (`plan`). Every clip
//! and scene is synthetic and built in code (`synthetic`, `stages`); no motion data is needed.

#![cfg(test)]

mod driver;
mod episode;
mod helper;
mod layer_bodies;
mod layer_times;
mod layers;
mod physics;
mod plan;
mod shoves;
mod stage;
mod stages;
mod synthetic;
mod walk;
