# motion-drive

Drives the doll with clips: it loads a scene with its body and clips and says what the doll should be
doing at any time of an episode. It never depends on a viewer.

## The parts

| Part | Job |
|---|---|
| `clips` | reads the clips of a scene from the data folder, with the SHA-256 of every file |
| `Stage` | a scene with its body and clips; nothing but `Stage::load` and `Stage::of_scene` reads files |
| `Track` | the pose at an episode time: the base clip, placed in the scene by `motion_clips::PlacedClip`, with every later clip laid over it |

```rust,ignore
let stage = Stage::load(scene_file, root, data)?;
let track = Track::new(&stage, 1.0 / 60.0)?;
let reference = track.pose(seconds);   // None past the end of a clip that is not cyclic
let target = track.pose_held(seconds); // held at rest there; the pose the motors follow
```

A scene without clips has no reference pose, and its held pose is the rest pose of the body above the
start. A missing clip is reported with the path and `motion fetch-clips`; a missing body with its path
and the advice to run from the root of the repository.

A later clip (a punch over a walk) moves every joint but the legs and aims the chest as in its own
clip, within the limits of the spine; it blends in and out over 0.25 s
([`scene.md`](../../docs/contracts/scene.md), "A clip over another"). `Track::layer_times` says when
each one plays. One that is cyclic or plays for less than 0.5 s is refused.

## What P10 may replace

P10 takes `Track` for its reward and adds the policy to the targets; `Stage` stays the way a scene is
read.

## Tests

The tests need no motion data: `tests/drive/synthetic.rs` builds a walk, a punch and a scene for the
human body in code, and says so.
