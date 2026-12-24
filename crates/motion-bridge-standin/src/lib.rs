//! The native module of `motion_bridge_standin`: a stand-in environment for the bridge's tests.
//!
//! Empty for now; later tasks of phase P05 add the stand-in.

use pyo3::prelude::*;

/// The extension module `motion_bridge_standin._native`.
#[pymodule]
mod _native {}
