# Scene format

A scene is a fixed situation to run a body in: which body, what ground, how it starts, which clips
play, which pushes it gets and how the helper is set. Tests, evaluations and recordings name a scene
so that every run starts the same way.

- **File name:** `<name>.scene.ron`, text in RON. Written by hand.
- **Example:** [`examples/bumps.scene.ron`](examples/bumps.scene.ron), the example doll on bumpy
  ground with two clips, a shove and a helper. The clips are not in the repository.
- **Code:** `motion_formats::scene` has `load`, `save`, `validate` and `check_with_body`;
  `motion_formats::ground` has `heights`, which turns a bumpy ground into its grid of heights.
- **Version:** 1. A file of another version is refused; there is no migration.

Optional keys may be left out. In RON they are written without `Some`, and a vector is `(x, y, z)`.

## Keys

The top level and the keys that every format has:

| Key | Content |
|---|---|
| `format` | always `"scene"` |
| `version` | always `1` |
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
| `upright_stiffness` | the torque that keeps the body upright, N·m/rad |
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
  step 0 included. At episode time `t` a clip is played at `from + (t - start_step·dt)`.
- How a clip's height follows the bumps of the ground, and how a later clip is laid over the first,
  is left to P08.
- A shove pushes the part with `force` during the steps `start_step` to `start_step + steps - 1`.
- The files a scene names are not opened by `validate`: CI has no clips.
  `check_with_body(scene, body)` checks that every shoved part is a part of the body; whoever loads
  both calls it, and so does the episode reader.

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
- a first clip that does not start at step 0, or a clip that starts before the one ahead of it;
- the pose `Clip` without a clip, or with an empty list of clips;
- a `body` or clip `file` that is empty, absolute (also `C:/…`), has a `..` component or a `\`;
- negative friction, height, `from` or helper value, or any number that is not finite;
- a cell size or a ground size that is not positive, a ground size that is not a whole number of
  cells, or one of more than 4096 cells;
- an empty name or part name;
- with the body (`check_with_body`): a shove on a part the body does not have.

Validation reports every broken rule at once; a parse error stops at the first.
