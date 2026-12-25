# 0013 · How a clip, a helper and a punch drive the doll

## Status

proposed · 2026-12-25 · Jann chose the crate, the helper, the layering, the new scene keys and the
rule for keeping pace in the brainstorming of P08; accepted when Jann merges the P08 spec PR.

## Decision

- **One crate, `motion-drive`,** turns a scene into controls for the world: clip targets, helper and
  shoves are three separate parts, called directly. Every phase that plays a scene uses it.
- **The helper is a capped spring force** on the pelvis, computed once per step from the state at its
  start. Upward force, sideways force and upright torque have their own spring and their own limit,
  all of them settings of the scene. It never pulls down.
- **A clip laid over a walk** takes the whole upper body; legs and root stay with the walk. The chest
  is turned in the world as in the laid clip, as far as the limits of the spine allow. Blending takes 0.25 s at both ends, and a strike is
  searched only between the blends.
- **A setting "keeps pace"** when the mean pelvis drift is below 50 cm. The best setting of R1 is the
  one with the lowest helper share among those that stay up and keep pace.

## Why

A plain force fits the world as it is, and the recorded force is the applied one. In a probe a
blend of 0.1 s threw the arm at 11 to 13 m/s, faster than the punch itself (6.9 m/s), so the peak of
the blend was measured instead of the punch. The umbrella asks for settings that keep pace without
saying what that is.

## Options considered

- Driving inside `motion-sim`: the simulation would depend on clips.
- A spring joint in Rapier's solver: calm at any damping, but it also pulls down and its force has to
  be read back.
- The upper body relative to the hips, or the punching arm alone.
- One spring for lift and sideways force: no change of the scene format, but both would be swept
  together.

## Consequences

The scene format becomes version 2, with `side_stiffness` and `side_damping`. The damping of the
upright torque has an upper bound that depends on the body: 100 N·m·s/rad made the torque flip from
step to step, 50 did not. P10 lowers the limits of the same helper during training, and R3 compares
with the best setting defined here. The number of internal solver iterations is a decision of its own,
before P09 trains.
