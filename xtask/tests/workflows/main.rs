//! The shape of the GitHub Actions workflows and of the two local actions under `.github/`.
//!
//! CI is thin over xtask: a job checks out, sets up and runs `cargo xtask …`, and the workflow
//! files hold triggers, runners, caching and permissions and nothing else. These tests parse the
//! real files, so a change that breaks a rule of `docs/gate.md` §1 fails here, before it fails on
//! GitHub.

mod caches;
mod ci;
#[path = "../common/mod.rs"]
mod common;
mod platforms;
mod security;
mod support;
