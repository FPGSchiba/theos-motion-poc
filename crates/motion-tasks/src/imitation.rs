//! The imitation task: the doll learns to follow the walk clip.
//!
//! This part holds what is read before any episode runs (the settings, the curriculum levels and the
//! two files a run depends on) and what the doll is shown: the clip as a reference, the layout and
//! the observation.

pub mod files;
pub mod layout;
pub mod levels;
pub mod observe;
pub mod reference;
pub mod settings;
