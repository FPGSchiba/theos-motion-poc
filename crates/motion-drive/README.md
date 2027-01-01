# motion-drive

Drives the doll with clips: it loads a scene with its body and clips, says what the doll should be
doing at any time of an episode, and runs the scene. It never depends on a viewer.

## The parts

| Part | Job |
|---|---|
| `clips` | reads the clips of a scene from the data folder, with the SHA-256 of every file |
| `Stage` | a scene with its body and clips; nothing but `Stage::load` and `Stage::of_scene` reads files |
| `Track` | the pose at an episode time: the base clip, placed in the scene by `motion_clips::PlacedClip`, with every later clip laid over it |
| `helper` | the wrench on the pelvis from the settings of the scene |
| `Shoves` | the pushes of a step |
| `Driver` | the three together as the `Controls` of a step, and the states a world starts with |
| `episode` | runs a stage to an `Episode` and its `Reference`, and to a recorder if there is one |
| `sweep` | the plan file, the grid of helper settings, the punches, and the values of R1 (`Sweep`) |

```rust,ignore
let stage = Stage::load(scene_file, root, data)?;
let track = Track::new(&stage, 1.0 / 60.0)?;
let reference = track.pose(seconds);   // None past the end of a clip that is not cyclic
let target = track.pose_held(seconds); // held at rest there; the pose the motors follow
```

A scene without clips has no reference pose, and its held pose is the rest pose of the body above
the start. A missing clip is reported with the path and `motion fetch-clips`; a missing body with
its path and the advice to run from the root of the repository.

A later clip (a punch over a walk) moves every joint but the legs and aims the chest as in its own
clip, within the limits of the spine; it blends in and out over 0.25 s
([`scene.md`](../../docs/contracts/scene.md), "A clip over another"). `Track::layer_times` says when
each one plays. With a `hold` it stands still at a time of its own until a step, and that time counts
in how long it plays. One that is cyclic, plays for less than 0.5 s or is held past its end is
refused.

## Running a scene

```rust,ignore
let setup = Setup { settings: &settings, commit, conditions: None };
let played = episode::run(&stage, &setup, None)?;     // the episode and its reference
let again = episode::reference(played.episode.header(), data)?; // from the clips, by their hashes
```

- In step `n` the motors follow the track at `(n+1)·dt` and the helper answers to the states and the
  track at `n·dt`. The reference of the step is the track at `(n+1)·dt`.
- An episode ends with `Stopped` at the first step the metrics count as broken, with `Fell` at the
  first fall, and else with `Finished`. The step that ends it is part of it.
- Rapier hides some absurd inputs: a single shove of 1e30 N gives no NaN but stops the part for a
  step, since the length of its velocity overflows.
- On bumpy ground only the start is raised by `height`; the track and the reference stay level.
- `Sweep::prepare` finds every problem that can be known without simulating; `Sweep::run` then runs
  one `rayon` job per episode and keeps only its totals. The totals are added in the order of the
  jobs, so the outcome is the same for any number of threads.
- A punch run lasts from step 0 to the end of its last clip, whatever `steps` the scene has. Its
  attempt lies between the two blends. A last clip with a `hold` is refused, since its start moves and
  the step it is held until does not.

## The sweep

`motion sweep --plan scenes/r1.sweep.ron --out <results file>` runs the grid of helper settings, the
100 punches and the fixed scenes of [`scenes/`](../../scenes/README.md) (spec §5.6). Run it from the
root of the repository.

**Safe damping of the helper.** The upright torque chatters when `upright_damping` is too high for
the body: with the human body and `upright_stiffness` 1000 N·m/rad, 10 to 50 N·m·s/rad was calm,
and at 100 the torque flipped by 645 N·m from step to step (spec §5.3, §3.1). A scene is not
refused for it; all fixed scenes use 20.

## What P10 may replace

P10 takes `Track` for its reward and adds the policy to the targets; `Stage` stays the way a
scene is read.

## Tests

The tests need no motion data: `tests/drive/synthetic.rs` builds a walk, a punch and a scene for the
human body in code, and says so.
