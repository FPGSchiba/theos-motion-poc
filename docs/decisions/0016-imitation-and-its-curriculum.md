# 0016 · Imitation corrects the clip, and a curriculum takes the helper away

## Status

proposed · 2026-12-26 · Jann chose the place of the level, what the policy controls, how far the
helper goes down and how falls are counted in the brainstorming of P10; accepted when Jann merges
the P10 spec PR.

## Decision

- **A curriculum has one level for the whole run, and it changes only at a checkpoint.** The trainer
  measures the share of episodes that lasted to their end since the last checkpoint. When it is high
  enough, it builds the environments of the next level. The level is an argument of the task's
  factory. The trainer does not know what a level means.
- **The policy gives corrections to the clip's joint angles.** The helper stays P08's spring; the
  policy does not steer it, and pays for its force in the reward.
- **The helper starts at the best setting of R1, and its limits go down in steps to zero.** R3 is
  measured at the last level the run passed.
- **The falls of R3** are counted on 40 generated shove scenes of 30 s with fixed seeds; the three
  fixed shove scenes must have no fall. P08's best setting runs on the generated scenes too.

## Why

An episode is decided by its seed alone (decision 0010) and a run resumes exactly (decision 0011);
a level that changes only where all environments restart anyway keeps both promises without a change
of the bridge. A correction of 0 is P08's doll, so R3 compares the same body, clip and helper with
and without learning. Taking the helper to zero shows how little help is enough, not only whether
half is. The fixed shove scenes last 1.5 minutes, too short for "1 fall per 10 minutes".

## Options considered

- A level that the trainer changes at any time through `reset(options)`, or one per environment.
- Whole joint angles as the action, or a policy that also steers the helper.
- Stopping the helper at the share that R3 asks for.
- Counting falls on the three fixed scenes only.

## Consequences

- The level moves at most once per checkpoint, so a run needs at least as many checkpoints as levels.
- A checkpoint folder of a run with a curriculum also holds `curriculum.json`.
- `motion eval imitation` picks the newest checkpoint whose level was passed, not the best one on the
  test scenes.
- P12 can use the same curriculum table and the same kind of action.
