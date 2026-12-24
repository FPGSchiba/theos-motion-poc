# 0009 · A recorder is called directly, and rerun stays in a crate of its own

## Status

proposed · 2026-12-24 · chosen by Jann in the brainstorming of P04; accepted when Jann merges the P04
spec PR.

## Decision

Whoever steps a world hands each step to a `Recorder` with a direct call. The trait and the file
recorder are in `crates/motion-record`, which knows only `motion-formats`. The rerun recorder is in
`crates/motion-viewer`; simulation and trainer never depend on it.

After an error a recorder is dead, and the caller decides: an evaluation or a measurement stops with
the error, training warns once and goes on without recording.

`deny.toml` gets two exceptions for rerun, RUSTSEC-2024-0436 (`paste`) and RUSTSEC-2026-0543
(`chrono`), in a pull request of its own. `motion replay` starts the viewer through `uvx`, pinned to
the version of the SDK, 0.47.0.

## Why

Writing an episode of 30 s takes about 3 ms, so a thread would solve a problem we do not have and
would report errors late. The two advisories say "unmaintained" and not "vulnerable", have no fixed
version, and come with every use of rerun from Rust. `uv` is a tool of the gate already.

## Options considered

- A channel to a writer thread.
- The interface in `motion-formats`: every change would wait for Jann.
- The viewer in Python: outside `deny`, but with a second reader, ground and kinematics.
- A `rerun` installed by hand: its version drifts from the SDK's.

## Consequences

P05 and P09 to P12 record through the trait. An update of rerun moves the SDK and the viewer together
and checks whether the exceptions are still needed.
