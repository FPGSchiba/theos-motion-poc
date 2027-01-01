//! Behaviour tests of the file formats. One module per format, and the checks that go through
//! every example (`examples`) and every page (`pages`) of `docs/contracts/`.
//!
//! A new format adds its own module here, one row to the list in `examples.rs` and one to the
//! list in `pages.rs`.

#![cfg(test)]

mod body;
mod clip;
mod clip_body;
mod episode;
mod episode_damage;
mod episode_rules;
mod examples;
mod export;
mod layout;
mod pages;
mod physics;
mod results;
mod scene;
mod scene_v3;
mod strike;
mod strike_rules;
mod support;
