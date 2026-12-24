# 0008 · One sampler, one forward kinematics, and no pose past the end of a clip

## Status

proposed · 2026-12-24 · the end of a clip and the place of forward kinematics were accepted by Jann in
the brainstorming of P03; accepted when Jann merges the P03 spec PR.

## Decision

- Every phase that plays a clip uses the sampler of `motion-clips`, and every phase that needs the
  parts of a body from its joint rotations uses the forward kinematics in `motion-formats`. No phase
  writes its own.
- Past the end of a clip that is not cyclic there is no pose. Holding the last pose is a separate
  call that the caller chooses. A scene that starts such a clip at or past its end is refused.
- A clip file for a body holds only rotations that the body's joints can take.

## Why

P01 left the end of a clip open, and P02, P04, P07, P08 and P10 all meet it. A pose that is silently
held would falsify the position error, and motors would chase a frozen target unnoticed.
Our elbows and knees turn about one axis, a person's forearm also twists. If clip files kept the
twist, the position error of R3 would start at up to 6 cm in the prototype before anything is
simulated, with a limit of 5 cm.

## Options considered

- Holding the last pose by default: convenient for motors, wrong for metrics.
- An error past the end: every caller would have to check the time first.
- Forward kinematics in the clip crate: the viewer would depend on clips it does not need.

## Consequences

Whoever plays a punch decides what comes after it; for P08 that is part of laying one clip over
another. What the joints cannot follow is no longer in the clip file, so `motion fetch-clips` prints
how much was dropped. Changing the axes of a body needs its clips made again.
