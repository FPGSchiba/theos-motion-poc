//! Behaviour tests of the drive crate: loading a stage (`stage`), the walk (`walk`) and a clip over
//! it (`layers`, `layer_bodies`, `layer_times`), also held (`holds`), the helper (`helper`), the
//! shoves (`shoves`), the controls of a step (`driver`), a whole run (`episode`), the fixed scenes of
//! the repository (`fixed_scenes`), the doll in it (`physics`), the plan of a sweep (`plan`), a whole
//! sweep (`sweep`), its punches (`punches`) and what it refuses (`refusals`). Every clip and scene is
//! synthetic and built in code (`synthetic`, `stages`, `sweeps`); no motion data is needed. The
//! tests of the real clips (`real`) are ignored without them.

#![cfg(test)]

mod driver;
mod episode;
mod fixed_scenes;
mod fixture_clips;
mod helper;
mod holds;
mod layer_bodies;
mod layer_times;
mod layers;
mod physics;
mod plan;
mod punches;
mod real;
mod refusals;
mod results;
mod shoves;
mod stage;
mod stages;
mod sweep;
mod sweeps;
mod synthetic;
mod walk;
