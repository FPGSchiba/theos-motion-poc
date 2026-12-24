# 0012 · What the result measures mean

## Status

proposed · 2026-12-24 · Jann chose the joint error relative to the pelvis and metrics over whole
episodes in the brainstorming of P07; accepted when Jann merges the P07 spec PR.

## Decision

The measures of R1 to R4 that come from episodes are computed by one crate, `motion-metrics`, as
functions over a whole episode in memory. `docs/specs/phases/P07-metrics.md` §5 defines them. Three
points bind every later phase:

- **The "mean joint position error to the clip" of R3 is relative to the pelvis:** both poses are
  moved so that the centres of the pelvises coincide, and are not turned. The drift of the pelvis
  from the clip's path is reported beside it and has no limit.
- **Every measure ends at the first fall**, and time after it does not count in "falls per minute".
  The number of falls and the measured time are always reported with the other measures.
- **The detection settings are fixed before any run:** `min_speed` 3 m/s, `min_gap` 15 steps,
  `window` 6 steps.

## Why

The umbrella gives 5 cm without saying against what, and the published 3–5 cm come from both ways of
measuring. In the world, one shove that moves the body 30 cm would fail R3 with a perfect pose, and
the height of a clip on bumpy ground is not defined before P08.

## Options considered

- The error in the world: stricter, and it also measures whether the body keeps to its path.
- Metrics that take one step at a time: constant memory, but each keeps its own state, and the
  search for strikes needs a buffer to look ahead.
- Metrics in Python: a second reader for episodes, and P08's sweep would depend on Python.

## Consequences

The measure of R3 is the easier of the two, so the drift must be read with it. P08, P10 and P11 use
this crate and define no measure of their own for the same thing. Changing a definition after a run
makes its results incomparable, and needs a new decision.
