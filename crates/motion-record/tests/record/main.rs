//! Behaviour tests of the recorders: the interface and the tee with stand-ins (`recorder`), the
//! file recorder on real files (`file`), and the dependency rule (`dependencies`).

#![cfg(test)]

mod dependencies;
mod file;
mod recorder;
mod support;
