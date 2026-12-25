# motion-clips

Playing clips for the motion proof of concept (phase P03).

- `rotation`: rotation vectors (`exp`, `log`, `angle`), `about_y`, `yaw` and the conversions between
  the `f32` arrays of the files and `glam`'s `f64` types. Every sine, cosine and arc function comes
  from `libm`, so results are the same on every machine.
- `ClipSampler`: a retargeted clip as cubic curves (a Hermite curve for positions, one in the
  rotation vector for rotations). `sample` gives a `Pose`, `None` past the end of a clip that is not
  cyclic; `sample_held` holds the nearest end at rest. Cyclic clips wrap, and each cycle adds the turn
  and the way of the first. Angular velocity is the exact derivative of the curve.
- `Pose::targets(&body)` gives the angle and angular velocity of every axis in the axis order of
  `docs/contracts/body.md`. `ExactPose` is the same pose in `f64` (`sample_exact`).
- `PlacedClip`: the first clip of a scene laid in the scene. `PlacedClip::first` turns it by the
  start's `yaw`, moves it so that the pelvis at `from` is above the start position and plays it
  from `from` at its `start_step`; a `from` at or past the end of a clip that is not cyclic is an
  error. `sample` gives the pose at an episode time (`None` where the clip has none) and
  `sample_held` holds the nearest end at rest.
- `part_states(&body, &pose)`: the place, rotation, velocity and angular velocity of every part of
  the body for a `Pose`, in the order of `body.parts`.

Cargo joins features across the workspace, so a maths feature of `glam` that we ask for (`libm`,
`fast-math`) would change what Rapier computes. `std` is on through Rapier anyway, so `glam`'s own
functions with sines use the system's, and ours call `libm` directly.
`tests/glam_features.rs` checks this.

`tests/fixtures/standin.body.ron` is a stand-in for `bodies/human.body.ron`. The tests keep the
stand-in, although the real file is on `main`, so that tuning its sizes does not change their
numbers; `tests/import/human.rs` of `motion-import` checks that both have the same parts, joints
and axes. All test clips are synthetic.
