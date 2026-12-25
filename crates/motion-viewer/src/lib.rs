//! The viewer of the motion proof of concept (P04 §6).
//!
//! [`picture`] holds the maths: plain values of what is to be seen, without any viewer.
//! [`rerun_recorder`] writes them to the viewer rerun, and [`layout`] arranges its views.
//! [`replay`] writes episode files into a recording, and [`launch`] opens it in the viewer.

pub mod error;
pub mod launch;
pub mod layout;
pub mod picture;
pub mod replay;
pub mod rerun_recorder;
mod shapes;
