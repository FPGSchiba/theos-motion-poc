//! The native module of `motion_bridge`: the batch of environments, seen from Python.
//!
//! Empty for now; later tasks of phase P05 add the batch.

use pyo3::prelude::*;

/// The extension module `motion_bridge._native`.
#[pymodule]
mod _native {}
