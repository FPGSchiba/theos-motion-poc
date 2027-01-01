//! The strike task: the doll walks with its fists in guard and learns to hit a target at a time.
//!
//! The modules hold what is read before any episode runs: the settings with the levels of the
//! curriculum, and the files a run depends on; and the strikes of an episode.

pub mod files;
pub mod schedule;
pub mod settings;
