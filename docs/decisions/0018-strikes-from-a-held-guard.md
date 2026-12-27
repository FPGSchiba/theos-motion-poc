# 0018 · Strikes start from a held guard, and hit at the due time

## Status

proposed · 2026-12-27 · Jann chose the guard, the hold in the scene, one new policy and the measure at
the due time in the brainstorming of P12; accepted when Jann merges the P12 spec PR.

## Decision

- **The doll walks with its fists in guard** until it is told to strike, 110 to 600 ms ahead.
- **A clip of a scene can be held:** an optional key `hold` keeps it at a time of its own until a
  step. The guard is such a hold, and its end decides when the punch lands. The scene format becomes
  version 3. Scenes of version 2 are still read, since the key is optional.
- **One new policy moves the whole body.** It gives corrections to the clip's angles, as in decision
  0016, and uses the same curriculum.
- **R4's "within 0.2 m of the target" is measured at the due time,** not at the closest moment. The
  closest distance is reported beside it.

## Why

The punch clip needs 617 ms from the walk to its peak, but only 84 ms from its guard. So only a doll in
guard can be asked for a strike in 110 ms. The hold belongs in the scene, because recordings, metrics
and the viewer take from there what the doll should do. A blend of two copies of the clip would show
the policy a strike before it is told. A distance at the due time tests aim and timing together.

## Options considered

- Walking with swinging arms before the strike.
- Two copies of the clip blended over each other, or the timing only inside the task.
- Going on from P10's policy, or a small policy over P10's frozen one.
- The closest distance during the strike, as DeepMimic counts a hit.
- Refusing scenes of version 2, as the contracts do so far, and merging only after P11's answer.

## Consequences

- The reader of scenes accepts versions 2 and 3, the second exception to "one version per format".
  Refusing version 2 would make the recordings of P08 and P10 unreadable, and `motion compare` reads
  them at every run. Jann had not seen this point when he chose the hold.
- R4 says nothing about a strike out of swinging arms.
- R4 is stricter than the source of its limit.
