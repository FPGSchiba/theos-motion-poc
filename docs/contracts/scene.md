# Scene format

A scene is a fixed situation to run a body in: which body, what ground, how it starts, which clips
play, which pushes it gets and how the helper is set. Tests, evaluations and recordings name a scene
so that every run starts the same way.

- **File name:** `<name>.scene.ron`, text in RON. Written by hand.
- **Example:** [`examples/bumps.scene.ron`](examples/bumps.scene.ron), the example doll on bumpy
  ground with two clips, a shove and a helper. The clips are not in the repository.
- **Code:** `motion_formats::scene` has `load`, `save`, `validate` and `check_with_body`;
  `motion_formats::ground` has `heights`, which turns a bumpy ground into its grid of heights.
- **Version:** 3. Versions 2 and 3 are read; a scene is always written as version 3. A file of
  another version is refused; there is no migration. Version 1 had no spring for the sideways
  force. Version 3 brings `hold` on a later clip. A scene of version 2 means the same in version 3
  with nothing to convert, since `hold` is optional.

Optional keys may be left out. In RON they are written without `Some`, and a vector is `(x, y, z)`.

## Keys

The top level and the keys that every format has:

| Key | Content |
|---|---|
| `format` | always `"scene"` |
| `version` | `3` when written; `2` is read too |
| `name` | the scene's name, not empty |
| `body` | the path of the body file from the repo root, with `/` |
| `ground` | `Flat` or `Bumpy`, below |
| `start` | where and how the body starts |
| `clips?` | the clips to play |
| `shoves?` | the pushes the body gets |
| `helper?` | the helper's settings; without the key there is no helper |
| `seed` | for everything random in the episode |
| `steps` | the duration in physics steps, above 0 |

The keys inside a ground:

| Key | Content |
|---|---|
| `friction` | 0 or more; a contact has the mean of the two sides, as in Rapier |
| `height` | `Bumpy` only: every height is within ±`height` m, 0 or more |
| `cell` | `Bumpy` only: the side of a grid cell in m, above 0 |
| `size` | `Bumpy` only: the side of the whole ground in m, a whole number of cells |
| `seed` | `Bumpy` only: the seed of the heights, which depend on nothing else |

The words that are values and not keys:

| Variant | Content |
|---|---|
| `Flat` | a plane at `y = 0` with `friction` |
| `Bumpy` | a square grid with `friction`, `height`, `cell`, `size` and `seed` |
| `Rest` | the body starts in its rest pose |
| `Clip` | the body starts in the pose and with the velocities of the first clip |

The start:

| Key | Content |
|---|---|
| `position` | x and z, in m, above which the pelvis starts |
| `yaw` | the turn about Y, in rad |
| `pose` | `Rest` or `Clip` |

One clip:

| Key | Content |
|---|---|
| `file` | the clip file, relative to `data/`: a plain relative path |
| `start_step` | the step the clip starts to play at |
| `from?` | where in the clip it starts, in s, 0 or more; 0 when left out |
| `hold?` | the clip stands still at a time of its own until a step, below; only on a later clip |

The hold of a clip, for example `hold: (at: 0.5333, until_step: 120)`:

| Key | Content |
|---|---|
| `at` | the time in the clip at which it is held, in s, at least `from` (at least 0 without `from`) |
| `until_step` | the step from which it plays on, at least the clip's `start_step`; it may lie beyond the end of the scene |

One shove:

| Key | Content |
|---|---|
| `part` | the name of the part pushed |
| `start_step` | the first step of the push |
| `steps` | how many steps it lasts, above 0 |
| `force` | newtons, in world axes |

The helper, with limits that are 0 or more like every value here:

| Key | Content |
|---|---|
| `hip_height` | the height it holds the hips at, m |
| `stiffness` | the lift, N/m |
| `damping` | the lift's damping, N·s/m |
| `side_stiffness` | the sideways force that pulls the pelvis along the clip, N/m |
| `side_damping` | its damping, N·s/m |
| `upright_stiffness` | the torque that turns the pelvis to that of the clip, N·m/rad |
| `upright_damping` | its damping, N·m·s/rad |
| `max_up_force` | the most force it lifts with, N |
| `max_side_force` | the most force it pushes sideways with, N |
| `max_upright_torque` | the most torque it keeps the body upright with, N·m |

## Rules

- Metres, seconds, radians, newtons. Y is up and a character faces +Z. NaN and infinity are
  rejected everywhere, also when written in the text.
- Time is counted in physics steps. Step `n` covers `n·dt` to `(n+1)·dt`; the first step is 0.
- **The start.** With `Rest` the body stands in its rest pose; with `Clip` it has the pose and
  velocities of the first clip at its `from`, which is also where that clip starts to play. The
  body, and with it the clip's path, is turned by `yaw` about the vertical axis and then moved
  sideways so that the pelvis starts above `position`. The clip keeps this placement for the whole
  episode, and its own heading is not removed. On bumpy ground the body starts higher by `height`,
  so it never starts inside the ground.
- **Clips.** The first clip is the base and starts at step 0; each later clip starts at the
  same step as the clip listed before it, or later, so a punch may start at any step of a walk,
  step 0 included. At episode time `t` a clip is played at `from + (t - start_step·dt)`, unless it has a hold
  (see below).
- **Bumps.** A clip does not follow the bumps of the ground: its path stays level, at its own height.
- **Later clips** are laid over what the clips before them give; see "A clip over another" below.
- A shove pushes the part with `force` during the steps `start_step` to `start_step + steps - 1`.
- The files a scene names are not opened by `validate`: CI has no clips.
  `check_with_body(scene, body)` checks that every shoved part is a part of the body; whoever loads
  both calls it, and so does the episode reader.

## A clip over another

The first clip, the base, moves the whole body. Every later clip is laid over what the clips before it
give, while it plays. `motion_drive::track` does it, for the motor targets and for the poses the body
is compared with.

- **Legs and root** always come from the base. A leg joint is one on the way from the pelvis to a part
  with the role `Foot`. **All other joints** come from the later clip.
- **The chest's aim.** For a joint of the upper body whose parent is the pelvis, the rotation is
  `inverse(B) · turn(yaw) · P · r`: `B` is the base's pelvis rotation in the world, `P` the later
  clip's own pelvis rotation and `r` its joint rotation. So the chest stands in the world as in the
  later clip, turned only by the scene's `yaw`. Then every angle of this joint is clamped to its
  limits. This assumes that the base walks along the scene's `yaw`.
- **Blend.** The weight `w` of the later clip goes from 0 to 1 over the first 0.25 s and back over the
  last 0.25 s of the part of the clip that plays, smoothed by `3w² - 2w³`. Rotations are blended by
  slerp along the shorter way, and velocities are the derivative of the blended rotation.
- **Hold.** A clip with `hold` plays from `from` to `at`, keeps that pose with all velocities 0
  until the start of step `until_step`, and then plays on from `at`. With `s = from + (t - start_step·dt)`
  and `t_at = start_step·dt + (at - from)`, the time in the clip at episode time `t` is `s` before
  `t_at`, `at` from `t_at` until `until_step·dt`, and `at + (t - until_step·dt)` from then on.
  Within 1 ms of either end of the hold the velocity is the track's usual central difference. A
  clip that reaches `at` only after `until_step` is not held at all: its poses are those of the same
  clip without `hold`. The velocities of the blended pose still follow the blend and the aim of the
  chest; only the held clip's own velocities are 0.
- **Hold and blend.** The blends count in episode time, so a clip can blend in while it is held.
  The 0.5 s that a later clip has to play after its `from` include the hold.
- **Only a later clip may have `hold`.** On the base it is refused, since the walk would stop.
  `at` beyond the clip's end is an error when the clips are loaded.
- **Version 2 with a hold.** A scene that says `version: 2` but has a `hold` is read: the key
  means the same in both versions.
- A later clip that is cyclic, or that has less than 0.5 s to play after its `from`, is an error when
  the clips are loaded. It may still be playing when the scene ends.

## The helper

The helper is a capped spring force on the centre of the pelvis. It is computed once per step, from
the states at the **start** of step `n` and the clips at the same time, `n·dt`. `clamp` of a vector
shortens it to the limit and keeps its direction.

| Part | Formula |
|---|---|
| Upward force | `clamp(stiffness · (hip_height - y) - damping · v_y, 0, max_up_force)` |
| Sideways force | `clamp(side_stiffness · Δp + side_damping · Δv, max_side_force)` |
| Upright torque | `clamp(upright_stiffness · e + upright_damping · Δω, max_upright_torque)` |

- `y` and `v_y` are the height of the pelvis above `y = 0`, also on bumps, and its speed upwards. The
  helper lifts and never pulls down.
- `Δp`, `Δv` are the horizontal differences of place and velocity, the clip's pelvis minus the body's.
- `e` is the rotation vector of `clip · inverse(body)` of the two pelvis rotations in world axes, at
  most π long, and `Δω` the difference of the angular velocities. So the torque follows tilt and
  heading.
- Without clips the pelvis is held at rest above `position`, turned by `yaw`.
- The three limits are independent: one at its limit does not change the others. A limit of 0
  switches its part off.
- **Safe damping.** The upright torque chatters when `upright_damping` is too high for the body. With
  the human body and a stiffness of 1000 N·m/rad, 10 to 50 N·m·s/rad was calm and at 100 the torque
  flipped by 645 N·m from step to step (P08 spec, §3.1). A scene is not refused for it.

## The bumpy ground

`motion_formats::ground::heights(&Ground)` gives `None` for a flat ground and for a bumpy one a
`HeightGrid` with `cells`, `cell` and `heights`, so that the simulation and a viewer agree without
sharing Rapier.

- The ground is `size` wide around the origin and has `cells = size / cell` cells along a side and
  `(cells + 1)²` points. `size` is a whole number of cells when `size / cell`, in `f64`, is within
  1e-3 of an integer from 1 to 4096. The limit keeps a small file from asking for terabytes.
- **Point order.** `z` runs from `-size/2` upwards in the outer loop and `x` likewise in the inner
  one: point `(x, z)` is `heights[z·(cells + 1) + x]`, and `HeightGrid::at(x, z)` reads it.
- **Generator.** Point `k` takes the `k`-th output `u` of SplitMix64 started at the ground's `seed`:
  `state += 0x9E3779B97F4A7C15`, then `z = state`, `z = (z ^ (z >> 30)) · 0xBF58476D1CE4E5B9`,
  `z = (z ^ (z >> 27)) · 0x94D049BB133111EB`, `u = z ^ (z >> 31)`, all in 64 bits with wrap-around.
  With seed 0 the first outputs are `0xE220A8397B1DCDAF`, `0x6E789E6AA1B965F4` and
  `0x06C45D188009454F`.
- **Height.** `(2·(u >> 11)·2⁻⁵³ − 1)·height`, computed in `f64` and stored as `f32`: evenly spread
  over ±`height`.

## Rejections

A file is refused, and the problem names the key, when it has:

- an unknown key, at any level, also inside `Bumpy(…)`; or text after the value;
- a duration of 0 steps;
- a shove or clip that starts at or after the end of the scene;
- a shove of 0 steps;
- a `hold` on the first clip (`clips[0].hold`), an `at` that is not finite, below `from` or, without
  `from`, below 0 (`clips[1].hold.at`), or an `until_step` before the clip's `start_step`
  (`clips[1].hold.until_step`); an `until_step` beyond the end of the scene is fine;
- a first clip that does not start at step 0, or a clip that starts before the one ahead of it;
- the pose `Clip` without a clip, or with an empty list of clips;
- a `body` or clip `file` that is empty, absolute (also `C:/…`), has a `..` component or a `\`;
- negative friction, height, `from` or helper value, or any number that is not finite;
- a cell size or a ground size that is not positive, a ground size that is not a whole number of
  cells, or one of more than 4096 cells;
- an empty name or part name;
- with the body (`check_with_body`): a shove on a part the body does not have.

Validation reports every broken rule at once; a parse error stops at the first.
