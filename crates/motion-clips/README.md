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

`glam` is used with `f64` and `nostd-libm` only, as Rapier does: Cargo joins features across the
workspace, so a maths feature of ours would change what Rapier computes. Since `std` is on through
Rapier, `glam`'s own functions with sines use the system's, so ours call `libm` directly.
`tests/glam_features.rs` checks this.

`tests/fixtures/standin.body.ron` is a stand-in for `bodies/human.body.ron` (P02's table). Tests of
other crates may read it until the real file is on `main`. All test clips are synthetic.
