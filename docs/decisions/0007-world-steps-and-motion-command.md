# 0007 · The caller steps the world, the body rests in a T-pose, one `motion` command

## Status

proposed · 2026-12-24 · Jann chose the three points in the brainstorming of P02; accepted when Jann
merges the P02 spec PR.

## Decision

- **Steps.** Whoever runs an episode owns the loop and calls `world.step(&controls, &mut step)` of
  `motion-sim`. The step is the record of the episode contract. The simulation knows no recorder, no
  viewer, no Python and no rewards.
- **Rest pose.** `bodies/human.body.ron` rests with the arms out to the sides and the legs straight.
- **Command line.** One thin crate, `crates/motion-cli`, builds the binary `motion`: one module and
  one enum line per command, with the work in the phase's library crate. The first build session to
  start creates it in a small PR of its own, by default P02, after messaging the others. It comes
  with one shared helper for the command, commit and machine of a results file.

## Why

Python decides when a training environment steps, so the world cannot own the loop. In a probe the
T-pose held walking, guard, punching and the arm raised sideways to overhead; arms hanging at rest
held no pose overhead, and arms forward at rest failed with the arm swung back. Four phases of wave
1 add a command to the same program and build at the same time.

## Options considered

- Steps: a world that owns the loop and calls observers; a channel to another thread.
- Rest pose: arms hanging, which leaves more room for walking; arms forward.
- Command line: one program per phase.

## Consequences

Every caller writes a short loop, or uses `run_scene`. An arm raised to the front until it points up
is almost half a turn from rest and does not hold. The rest pose is the zero of every motor angle,
so clips, layouts and policies depend on it: changing it later invalidates them all.
