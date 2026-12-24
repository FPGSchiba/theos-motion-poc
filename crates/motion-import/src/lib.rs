//! Importing motion files into clips of the P01 format.
//!
//! The crate reads bytes it is given; the file access and the downloads of `motion fetch-clips`
//! come from other modules. Every conversion uses `libm` for sine, cosine and the like, so a file
//! gives the same clip on every machine.

pub mod bvh;

pub use bvh::{ImportError, ImportOptions, import};
