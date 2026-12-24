//! The viewer of the motion proof of concept (P04 §6).
//!
//! [`picture`] holds the maths: plain values of what is to be seen, without any viewer.
//! [`rerun_recorder`] writes them to the viewer rerun, and [`layout`] arranges its views.

pub mod error;
pub mod layout;
pub mod picture;
pub mod rerun_recorder;
mod shapes;
