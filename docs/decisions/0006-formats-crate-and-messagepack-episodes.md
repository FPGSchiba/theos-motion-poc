# 0006 · One Rust crate for the shared formats, MessagePack for episodes

## Status

proposed · 2026-12-24 · the crate, its name and MessagePack were chosen by Jann in the brainstorming
of P01; accepted when Jann merges the P01 spec PR.

## Decision

The shared formats are Rust types with validators in one crate, `motion-formats`, which knows nothing
of Rapier. Body and scene are RON; clip, layout, strike reports and results are JSON; an episode is a
stream of MessagePack records, one per step. Python reads only the exported layout JSON; the physics
settings of a policy pass through it as JSON text that it does not interpret.

Every file carries its format and version. A reader rejects a version it does not know; nothing is
migrated. Only results, which are committed, stay readable in every version they ever had.
The crate is a protected path, like the pages in `docs/contracts/`.

## Why

Six phases build against these formats at the same time, and only the layout crosses into Python. A
crate without Rapier can move into Theos-Engine as it is.
MessagePack keeps every bit of a float, NaN included, which JSON cannot; in two probes a 30 s episode took
3.4 and 5.1 MB against 6.9 and 8.9 MB as JSON lines.

## Options considered

- The crate plus generated JSON Schemas: more files to keep in step, for checks that miss the rules
  across fields.
- Schemas first, with code generated for Rust and Python: a generator to keep, and the validators
  still by hand.
- Episodes as JSON lines, or in MCAP, whose messages we would still have to define, or as rerun's
  `.rrd`, which would make every reader depend on the viewer.

## Consequences

An episode needs a tool to be read by a person. If Python later needs another format, the crate
exports JSON for it or gains a schema. Any change to a format is a PR of its own that waits for Jann.
