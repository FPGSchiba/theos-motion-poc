# P08 Driven Doll Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the doll follows a clip with its motors under a limited helper, takes shoves and punches out
of a walk, and `motion sweep` measures R1 over a grid of helper settings.

**Architecture:** the new crate `motion-drive` turns a scene into `Controls` for `motion_sim::World`
with three independent parts, `track`, `helper` and `shoves`, put together by `driver`. `episode`
runs a scene and returns an `Episode` with its `Reference`; `sweep` runs many of them with `rayon`
and gives values. `motion-cli` only parses, checks files, adds provenance and writes.

**Tech Stack:** Rust 1.99.1, `rapier3d` 0.36.1 through `motion-sim`, `motion-clips`, `motion-metrics`,
`motion-record`, `glam` 0.33 (`f64`), `libm` through `motion-clips`, `rayon`, `sha2`, `serde`, `ron`.

**Spec:** `docs/specs/phases/P08-driven-doll.md` ("the spec"; §n is its section n) and decision 0013.
`docs/contracts/scene.md` (version 2), `episode.md`, `strikes.md`, `results.md`, `body.md` bind too.

## Files and areas this phase touches

- New: `crates/motion-drive/**`, `scenes/**`, `crates/motion-cli/src/commands/sweep.rs`,
  `crates/motion-cli/tests/sweep.rs`
- Changed: `crates/motion-sim` (warning, bench), `crates/motion-clips` (`PlacedClip`),
  `crates/motion-metrics` (`helper`, `measure`), `crates/motion-cli` (`bench`, `measure`, the enum of
  commands), `Cargo.toml` (`[workspace.dependencies]` only), `Cargo.lock`, `docs/status.md`
- Protected and not changed on this branch: `crates/motion-formats/**`, `docs/contracts/**`. Their
  change was PR #37 (scene version 2), merged before this branch started.

## Global Constraints

From the umbrella spec, verbatim.

- **G1** Physics: `rapier3d` pinned with `=0.36.1`. Fixed step of 1/60 s. Impulse joints and 8
  solver iterations unless a phase spec, approved by Jann, records a measured reason for another
  choice in a decision.
- **G2** Training happens only inside Rapier. No other simulator is in the training or evaluation
  path.
- **G3** Determinism: the same build, seed, settings and inputs give the same episode, bit for bit,
  on the same machine. Every run records its Rapier version, physics settings, seed and git commit.
- **G4** Platforms: Windows 11 x64 first (Jann's training machine), macOS on Apple silicon second,
  Linux x64 for CI. Every PR runs on Linux; Windows and macOS run on every PR that touches code (not
  required). Before a phase is claimed done, `cargo xtask gate` and the phase's result commands run
  on Windows.
- **G5** Rust: stable toolchain pinned in `rust-toolchain.toml`, edition 2024, `unsafe_code`
  forbidden, `Cargo.lock` committed, all builds `--locked`.
- **G6** Python, where a phase uses it: one project managed by `uv` with a committed `uv.lock`;
  `ruff` for format and lint; `pytest` for tests.
- **G7** Errors in library crates are typed (`thiserror`); `anyhow` only in binaries. Logging with
  `tracing` in Rust and `logging` in Python.
- **G8** Motion data is never committed. A script fetches or converts it into `data/`, which git
  ignores. Every clip used for training allows commercial use and machine-learning training, and
  `data/LICENSES.md` (committed) records its source, URL, licence, date and SHA-256. Never used:
  AMASS, LAFAN1, the Bandai Namco sets, Mixamo, ActorCore, HiPHI, and anything marked
  non-commercial or forbidding ML. CMU only after Jann confirms its terms.
- **G9** Shared formats are contracts in `docs/contracts/` (P01). A phase uses a contract as
  written; changing one follows `CLAUDE.md`, "Parallel sessions".
- **G10** Every AC below has at least one test tagged with its id (`docs/gate.md` §4). Python tests
  use the same tag as a comment.
- **G11** Branches, commits and PR titles follow `CONTRIBUTING.md`.
- **G12** Every number a result question depends on is computed by a committed command and written
  to `docs/results/` with the command, commit and machine. No number is typed by hand.
- **G13** Architecture is decided per phase, in its brainstorming, with Jann. The phase spec names
  the approaches considered and why one was chosen; a choice that binds later phases becomes a
  decision in `docs/decisions/`.

The phase's acceptance criteria, verbatim.

**MP-08 Driven doll**
- MP-08.1 Motors track the clip's target angles and target velocities.
- MP-08.2 A helper on the pelvis has three separate limits: upward force, sideways force and upright
  torque; each is a setting of the scene.
- MP-08.3 Shoves follow the scene's schedule as force for a time on a named part.
- MP-08.4 `motion sweep` runs a grid of hip target, helper spring and the three limits over the
  fixed scenes and writes the measures of R1 to a results file.
- MP-08.5 A punch can start at any step of a walk; 100 such starts give strike reports.

**Rules for every task**

- Tests first. A test that proves an AC has `// AC: MP-08.n` directly above `#[test]`.
- Library code: no `unwrap`, `expect`, `panic`, `print`, `allow`; every public item documented; clippy
  pedantic is an error; `#[expect(…, reason = "…")]` only with a real reason. Files below 400 lines,
  functions below 50. Return new values instead of changing arguments, except reused buffers.
- `motion-drive` never depends on `motion-viewer`. Errors are `DriveError` (`thiserror`), whose text
  names the file, scene or key; logging with `tracing`.
- Geometry in `f64`; sines and arc functions through `motion_clips::rotation` (`libm`), so a run is the
  same on every machine as far as our code goes. Narrow only through `rotation::array`/`array3`.
- Time: step `n` covers `n·dt` to `(n+1)·dt`, `dt = 1 / steps_per_second` in `f64`. Targets and
  reference at `(n+1)·dt`, helper at `n·dt`.
- Tests need no clips (G8): they make synthetic ones and say so. Tests with the real clips are
  `#[ignore = "needs data"]`. Physics tests use tolerances; determinism tests compare bits.
- Paths through `std::path`; no OS assumptions. LF in files we write.
- No number, setting, scene or grid is changed to make a result look better (hard rule 8).
- Commits: `feat(sim|clips|metrics|cli): …` (`motion-drive` has the scope `sim`), at most 72
  characters, footers `Refs: MP-08.n`, `Phase: P08`, `Co-Authored-By: Claude Code <noreply@anthropic.com>`.
- Before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  the nextest of the crates touched, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`.
  Never push.

## Review Focus

Inputs the spec implies that are easy to miss; each has a test in the task named.

- A scene with a `yaw` other than 0 and a punch: chest and helper follow the turned walk, shoves stay
  in world axes (Tasks 3, 4, 5).
- A body whose pelvis is not `parts[0]`, without feet, or with joints listed child first (Tasks 3, 5).
- The command run in the wrong place: a sweep from another folder, without `data/`, or onto existing
  files says what to do and writes nothing (Task 8).
- A grid with no usable setting, and a sweep in which every punch misses, still give a valid file
  (Tasks 6, 7).
- A recorded episode measured with a clip that was fetched again and differs: an error that names the
  file, not a wrong joint error (Task 9).

## Decisions of this plan

- **Clips in `f64`.** `PlacedClip` gets `sample_exact` and `sample_held_exact`, so that a difference over
  2 ms is not made of `f32` numbers.
- **Slerp** is `a · exp(w · log(a⁻¹ · b))` with `rotation::{exp, log}`: `log` takes the shorter way, also for
  quaternions of opposite sign, and uses `libm`.
- **`Stage`** is a scene with its body and clips loaded. Everything below takes a `Stage`, so nothing but
  `Stage::load` reads files.
- **The damping of the lift** is `damping_per_stiffness · stiffness`, with 0.1 in the plan files: data,
  not a constant of the code.
- **Grid values are `f64`** in the plan file, so that a condition reads `0.9` and not `0.8999999761581421`.
- **Recordings** are written by `FileRecorder` while the scenes run; when the command fails afterwards it
  removes those it made, so that all files are there or none, as in `commands/files.rs`.
- **Totals are added in the order of the jobs**, after all of them are done, so that no value depends on
  the threads.
- **Strikes** of the grid and the fixed scenes are searched, as in `motion measure`; only the 100 punches
  have attempts.
- **A `Note` goes:** `measure::Note::NoReference` said that clips are not read yet. They are now.

---

### Task 1: Preparations in the existing crates

**Files:**
- Modify: `crates/motion-sim/src/world.rs` (`warn_of_ignored`, docs), `crates/motion-sim/src/bench.rs`,
  `crates/motion-sim/src/bench/crowd.rs`, `crates/motion-cli/src/commands/bench.rs`,
  `crates/motion-clips/src/placing.rs`, `crates/motion-metrics/src/helper.rs`
- Test: `crates/motion-sim/tests/sim/world.rs`, `crates/motion-sim/src/bench/tests.rs`,
  `crates/motion-cli/tests/bench.rs`, `crates/motion-clips/tests/placing.rs`,
  `crates/motion-metrics/tests/metrics/helper.rs`

**Interfaces:**
- Produces:
  - `motion_sim::bench::run(body: &Body, plan: &Plan, settings: &PhysicsSettings) -> Result<Vec<StepTime>, SimError>`
  - `motion bench --internal-pgs-iterations <n>`, at least 1; without it `standard()` as it is
  - `PlacedClip::sample_exact(&self, seconds: f64) -> Option<ExactPose>`,
    `PlacedClip::sample_held_exact(&self, seconds: f64) -> ExactPose`; `sample` and `sample_held` use them
  - the value `helper_side_share` in `%`, directly after `helper_share`

- [ ] **Step 1: `helper_side_share`, test first.** In `metrics/helper.rs`: 30 steps with helper force
  `[30.0, 100.0, 40.0]` on the walker (500 N) give `helper_side_share` 10.0 and `helper_share` 20.0;
  `[0, 100, 0]` gives 0.0; an episode of 0 steps has neither value; two episodes of 10 and 30 steps with
  50 N and 0 N sideways give 2.5. Then implement: the mean of `hypot(x, z)` over the weight, summed
  beside `shares`. Update tests that list every value name.
- [ ] **Step 2: exact poses.** Test in `placing.rs`: `Pose::from(&placed.sample_exact(t))` equals
  `placed.sample(t)` inside, `None` past the end, and `sample_held_exact` there has velocities 0.
- [ ] **Step 3: the bench takes settings.** Tests: `run` with settings of `internal_pgs_iterations` 0 or a
  wrong `rapier_version` returns the error of `physics_world` where that refuses it; the binary with
  `--internal-pgs-iterations 4` writes a file whose physics has 4 and otherwise equals `standard()`;
  `--internal-pgs-iterations 0` is a usage error (exit code 2). `Crowd::new` takes the settings.
- [ ] **Step 4: the world is silent.** Remove `warn_of_ignored`. Turn
  `shoves_and_helper_of_the_scene_are_logged_and_not_applied` into
  `shoves_and_helper_of_the_scene_are_not_applied`: same scene, still bit-equal to the plain one, and
  nothing is logged. The docs of `World::new` keep saying that the caller turns them into `Controls`.
  Drop `tracing` from the crate if nothing else uses it.
- [ ] **Step 5: checks and commits,** one per crate topic.

---

### Task 2: The crate `motion-drive`: stage, clips and the walk

**Files:**
- Create: `crates/motion-drive/{Cargo.toml,README.md}`, `src/lib.rs`, `src/error.rs`, `src/clips.rs`,
  `src/stage.rs`, `src/track.rs`
- Modify: root `Cargo.toml` (`motion-drive = { path = "crates/motion-drive" }`)
- Test: `crates/motion-drive/tests/drive/{main.rs,synthetic.rs,stage.rs,walk.rs}`

**Interfaces:**
- Consumes: Task 1's `PlacedClip::sample_exact`, `sample_held_exact`.
- Produces:
  ```rust
  pub struct LoadedClip { pub sampler: Arc<ClipSampler>, pub sha256: String }
  /// Reads the clips of `scene`, in its order, from `data`.
  pub fn clips::load(scene: &Scene, body: &Body, data: &Path) -> Result<Vec<LoadedClip>, DriveError>;

  pub struct Stage { pub scene: Scene, pub body: Body, pub clips: Vec<LoadedClip> }
  impl Stage {
      /// `scene_file` and the body it names are below `root`, the clips below `data`.
      pub fn load(scene_file: &Path, root: &Path, data: &Path) -> Result<Self, DriveError>;
      pub fn of_scene(scene: Scene, root: &Path, data: &Path) -> Result<Self, DriveError>;
  }

  pub struct Track { … }
  impl Track {
      pub fn new(stage: &Stage, step_seconds: f64) -> Result<Self, DriveError>;
      /// `None` where the base has no pose, and always without clips.
      pub fn pose(&self, seconds: f64) -> Option<Pose>;
      /// The pose motors and helper follow: held at rest where `pose` gives none.
      pub fn pose_held(&self, seconds: f64) -> Pose;
  }
  ```
  `synthetic.rs` (used by all later tasks): `human() -> Body`; `walk(&Body) -> Clip`, cyclic, 60 frames/s,
  one cycle of 1 s, 1.2 m forward, thighs, shins and upper arms swinging in opposite phase, pelvis at
  0.97 m bobbing ±2 cm; `punch(&Body) -> Clip`, not cyclic, 1.2 s, pelvis yawed by −0.6 rad, chest
  turning by 0.9 rad, right arm extended fastest at 0.6 s with a tip speed of 5 to 9 m/s relative to the
  pelvis; `walk_scene() -> Scene` with the helper of the spec §5.7 step 1; `Data`, a temporary folder
  with a space in its name that holds the clips as files. All say that they are synthetic.

- [ ] **Step 1: failing tests for loading** (`stage.rs`): the hash equals the SHA-256 of the file's bytes
  (compare with one computed in the test); a missing clip file gives a text with its path and
  `motion fetch-clips`; a clip made for another body names the file; a clip path below a folder with a
  space works; a missing body names the path and says to run from the root of the repository; a
  shove on an unknown part is refused (`check_with_body`).
- [ ] **Step 2: implement** `DriveError`, `clips::load` (`sha2`, lower-case hex) and `Stage`.
- [ ] **Step 3: failing tests for the walk** (`walk.rs`):
  - `// AC: MP-08.1` `the_track_of_one_clip_is_the_placed_clip`: for 0, 0.5, 3.7 and 29.9 s `pose` equals
    `PlacedClip::first(..).sample(t)`, for `yaw` 0 and 1.1 and a `from` of 0.3.
  - `past_the_end_the_pose_is_held_at_rest_and_there_is_no_reference_pose` with a base that is not cyclic.
  - `without_clips_the_pose_is_the_rest_pose_above_the_start`: `pose` is `None`; `pose_held` has all joints
    the identity, velocities 0, the pelvis above `position` at its rest height, turned by `yaw`; its
    targets are all 0.
- [ ] **Step 4: implement** `Track` with the base only; later clips of a scene are Task 3.
- [ ] **Step 5: README** (what the crate does, the parts, what P10 may replace), checks, commit.

---

### Task 3: A clip over the walk

**Files:**
- Create: `crates/motion-drive/src/track/layer.rs`, `src/track/blend.rs`
- Modify: `src/track.rs`, `src/error.rs`
- Test: `tests/drive/layers.rs`

**Interfaces:**
- Consumes: `Track`, `Stage`, `synthetic::{walk, punch}`.
- Produces:
  ```rust
  pub const BLEND_SECONDS: f64 = 0.25;
  /// When a later clip plays, in episode time; it has its full weight from `full_from` to `full_to`.
  pub struct LayerTimes { pub start: f64, pub full_from: f64, pub full_to: f64, pub end: f64 }
  impl Track { pub fn layer_times(&self) -> Vec<LayerTimes>; }   // one per later clip, in order
  ```

**The algorithm.** Rotations at a time `t`, before velocities:

1. `under` = the joints of the base at `t` (held where it has no pose).
2. For every later clip in order, with `τ = t − start` and `L = duration − from`: outside `0 ≤ τ ≤ L`
   nothing changes. Else `w = smooth(clamp(min(τ, L − τ) / 0.25, 0, 1))`, `smooth(w) = 3w² − 2w³`; for each
   joint that is not a leg joint `under ← slerp(under, over, w)`, where `over` is the clip's joint
   rotation at `from + τ`, and for a joint whose parent is the pelvis
   `clamped(inverse(B) · about_y(yaw) · P · r)` (§5.2). `clamped` is `joint_angles`, clamp to `limits`,
   `rotation_from_angles`.
3. Leg joints: every joint on the way from a part with the role `Foot` up to the pelvis.

Velocities: root and leg joints keep the base's. Every other joint has, while a later clip plays
(`0 ≤ τ ≤ L` of any), `frame⁻¹ · log(R(t+h) · R(t−h)⁻¹) / 2h` with `h = 1e-3` s; a side on which the base has no
pose while it has one at `t` is replaced by `t` itself (and the divisor by `h`). At other times the
base's velocity stays as it is, bit for bit.

- [ ] **Step 1: failing tests** (`layers.rs`), walk with a punch from step 120 unless said otherwise:
  - `// AC: MP-08.5` `legs_and_root_are_those_of_the_walk_at_every_step`: equal to the walk alone, exact,
    for every step of 270.
  - `// AC: MP-08.5` `the_chest_stands_as_in_the_punch_clip`: with weight 1 and the spine inside its limits,
    the chest's world rotation (`part_states`) is that of `about_y(yaw)·` the punch clip's own within
    1e-5, for `yaw` 0 and 0.8; a punch clip turned by a further 1.2 rad leaves the spine's Y angle at its
    limit (0.8726646 within 1e-5) and never beyond.
  - `// AC: MP-08.1` `the_velocity_is_the_derivative_of_the_angle_during_a_blend_and_after_it`: for the times
    of every step from 110 to 200, the target velocity of every joint with one axis is the central
    difference of its target angle over 2 ms within 5e-3 rad/s; for the joints with three axes compare
    rotation vectors within 5e-3.
  - `the_blend_is_smooth`: no axis of a target changes by more than 0.25 rad from step to step over the
    whole punch; before `start` and after `end` the pose equals the walk alone, exact.
  - `quaternions_of_opposite_sign_blend_the_short_way`: a punch clip with all quaternions negated gives
    the same poses within 1e-6.
  - `a_punch_at_step_0`, `a_punch_with_from`, `a_punch_longer_than_the_scene` have poses at every step;
    `two_punches_that_overlap`: during the overlap at full weight of the second, the arms are those of
    the second.
  - `a_later_clip_that_is_cyclic_or_plays_for_less_than_half_a_second_is_refused`: both name the clip;
    exactly 0.5 s is accepted.
  - bodies: without the role `Foot` all joints come from the punch; with a second joint from the pelvis
    to the upper body both joints are aimed; with the joints reversed in the file the parts are where
    they were.
  - a base that ends while the punch plays: `pose` is `None`, `pose_held` still plays the arms.
- [ ] **Step 2: implement.** `Track::pose_held` gives the base's hold with the layers over it.
- [ ] **Step 3: checks, commit.**

---

### Task 4: The helper and the shoves

**Files:**
- Create: `crates/motion-drive/src/helper.rs`, `src/shoves.rs`
- Test: `tests/drive/helper.rs`, `tests/drive/shoves.rs`

**Interfaces:**
- Produces:
  ```rust
  /// The wrench of §5.3; zeros when a number of `pelvis` is not finite.
  pub fn helper::wrench(settings: &HelperSettings, goal: &RootState, pelvis: &PartState) -> HelperWrench;
  pub struct Shoves { … }
  impl Shoves {
      pub fn new(scene: &Scene, body: &Body) -> Result<Self, DriveError>;
      pub fn in_step(&self, step: u32) -> impl Iterator<Item = Push> + '_;
  }
  ```

- [ ] **Step 1: failing tests for the helper,** all `// AC: MP-08.2`. Settings: `hip_height` 1.0,
  `stiffness` 1000, `damping` 100, `side_stiffness` 200, `side_damping` 20, `upright_stiffness` 50,
  `upright_damping` 5, limits 1e6 unless said. Goal at the origin's height, at rest.
  - up: `y` 0.9, `v_y` 0.2 → 80 N; `y` 1.1 at rest → 0, not −100; limit 50 → 50.
  - sideways: goal `(0.3, _, 0.4)` ahead, `Δv (1, _, 0)` → `(80, 80)`; with a limit of 10 the length is 10 and
    the direction stays; the height difference adds nothing sideways.
  - torque: the pelvis tilted by 0.2 rad about X against the goal → `(−10, 0, 0)`; `Δω (0, 2, 0)` adds
    `(0, 10, 0)`; a heading of 0.2 rad about Y is followed too; a turn of 3.1 rad gives 155 N·m the short
    way and one of 3.2 rad `50·(2π − 3.2)` the other way; the negated quaternion gives the same.
  - each limit alone: with one limit lowered so that it holds, the other two parts are the same bits;
    a limit of 0 gives exactly 0 in that part.
  - a goal turned by a `yaw` of π/2 with both pelvises turned: the force is in world axes.
  - a NaN or an infinity in any number of the pelvis gives zeros.
- [ ] **Step 2: failing tests for the shoves,** `// AC: MP-08.3`: a shove of 6 steps from step 120 pushes in
  120 to 125 and not in 119 or 126, with the index of its part and the force of the scene also when `yaw`
  is not 0; two that overlap are both given; one that lasts past the end of the scene, and
  `start_step + steps` near `u32::MAX`, do not overflow.
- [ ] **Step 3: implement, checks, commit.**

---

### Task 5: The driver and an episode

**Files:**
- Create: `crates/motion-drive/src/driver.rs`, `src/episode.rs`
- Test: `tests/drive/driver.rs`, `tests/drive/episode.rs`, `tests/drive/physics.rs`

**Interfaces:**
- Consumes: Tasks 2 to 4; `World`, `Controls`, `FallRule`, `Episode`, `Reference`, `Recorder`.
- Produces:
  ```rust
  impl Driver {
      pub fn new(stage: &Stage, settings: &PhysicsSettings) -> Result<Self, DriveError>;
      pub fn track(&self) -> &Track;
      /// The start of the pose `Clip`, raised by `height` on bumps; `None` for `Rest`.
      pub fn start(&self) -> Result<Option<Vec<PartState>>, DriveError>;
      /// Fills `controls` for step `step` from the states at its start.
      pub fn drive(&self, step: u32, states: &[PartState], controls: &mut Controls);
  }
  pub const CONTROLLER: &str = "clip motors and helper, no learning";
  pub struct Setup<'a> { pub settings: &'a PhysicsSettings, pub commit: &'a str, pub conditions: Option<Conditions> }
  pub type OpenRecorder<'a> = &'a (dyn Fn(&Header) -> Result<Box<dyn Recorder>, RecordError> + Sync);
  pub struct Played { pub episode: Episode, pub reference: Option<Reference> }
  pub fn episode::run(stage: &Stage, setup: &Setup<'_>, record: Option<OpenRecorder<'_>>) -> Result<Played, DriveError>;
  /// The reference of a recorded episode, from the clips in `data`, whose hashes must be the header's.
  pub fn episode::reference(header: &Header, data: &Path) -> Result<Option<Reference>, DriveError>;
  ```

- [ ] **Step 1: failing tests of the driver** (`driver.rs`):
  - `// AC: MP-08.1` `the_targets_of_a_step_are_the_clip_at_its_end`: for steps 0, 1, 121 and 200 of a walk
    with a punch, `controls.targets` equal `track.pose_held((n+1)/60).targets(body)`.
  - `// AC: MP-08.2` the wrench equals `helper::wrench` with the track at `n/60`; changing one limit of the
    scene changes that part of the wrench only; without `helper` it is zeros.
  - `// AC: MP-08.3` the pushes are those of `Shoves`.
  - a body whose pelvis is not the first part is held at its pelvis.
- [ ] **Step 2: failing tests of an episode** (`episode.rs`), scenes of at most 3 s:
  - the header: `controller`, the hashes, `physics`, `commit`, `conditions`, `start` = the track at time 0
    raised by `height` on bumps.
  - `// AC: MP-08.2` the wrench in a recorded step is the one computed from the states before it.
  - the reference has the pose of `(n+1)/60` for step `n` (`part_poses`), and none past the end of the base.
  - ends: `Finished` after `scene.steps`; a scene without a helper ends with `Fell`, its last step is the
    first that `FallRule` finds; a shove of 1e30 N ends with `Stopped` at the first step with a number that
    is not finite, and the metrics count 1 broken episode; a doll that walks off a small bumpy ground
    ends with `Fell` or `Finished`, never with an error.
  - two runs are equal bit for bit, contacts too (G3).
  - a recorder gets every step and the end: the file reads back as the returned episode; an error of the
    recorder is returned.
  - `reference` of the header equals the one of the run; a clip file with one byte changed is refused and
    the text has the file and `sha256`.
- [ ] **Step 3: failing physics tests** (`physics.rs`):
  - `// AC: MP-08.1` `a_doll_in_the_air_follows_a_slow_clip`: no gravity, 5 m up (a clip whose root is there),
    helper 10000 N/m and 1000 N·s/m each way, 1000 N·m/rad and 20 N·m·s/rad, limits 1e6; a clip that swings
    every tracked joint by ±0.3 rad at 0.5 Hz for 4 s. From 0.5 s on, the mean over steps and axes of
    |angle − target of the step| is below 0.02 rad. The same loop with all target velocities set to 0
    is at least twice as far off.
  - `// AC: MP-08.3` `a_shove_changes_the_momentum_by_force_times_time`: in the air without gravity, helper
    or clip, 6 steps of (300, 0, −120) N on the chest change the total momentum by (30, 0, −12) N·s within
    1 %.
  - `the_springs_of_our_scenes_do_not_chatter`: `walk_scene` for 5 s on ±5 cm bumps; from 0.5 s on the torque
    of the helper changes by less than 100 N·m from step to step.
- [ ] **Step 4: implement, checks, commit.** If a tolerance cannot be met, report the measured number and
  the reason; do not change gains.

---

### Task 6: The plan file, the grid and the best setting

**Files:**
- Create: `crates/motion-drive/src/sweep.rs`, `src/sweep/plan.rs`, `src/sweep/setting.rs`, `src/sweep/best.rs`
- Test: `tests/drive/plan.rs`, unit tests in `best.rs`

**Interfaces:**
- Produces:
  ```rust
  pub struct Plan { pub version: u32, pub grid_scenes: Vec<String>, pub other_scenes: Vec<String>,
      pub punch: PunchPlan, pub grid: Grid }                       // deny_unknown_fields everywhere
  pub struct PunchPlan { pub scene: String, pub part: String, pub first_start: u32, pub starts: u32 }
  pub struct Grid { pub hip_height: Vec<f64>, pub stiffness: Vec<f64>, pub damping_per_stiffness: f64,
      pub max_up_force: Vec<f64>, pub max_side_force: Vec<f64>, pub max_upright_torque: Vec<f64> }
  impl Plan { pub fn parse(text: &str) -> Result<Self, DriveError>; pub fn scenes(&self) -> Vec<&str>; }
  impl Grid { pub fn settings(&self) -> Vec<Setting>; }
  pub struct Setting { pub hip_height: f64, pub stiffness: f64, pub damping: f64, pub max_up_force: f64,
      pub max_side_force: f64, pub max_upright_torque: f64 }
  impl Setting {
      pub fn helper(&self, scene: &HelperSettings) -> HelperSettings;   // the other springs from the scene
      pub fn conditions(&self) -> BTreeMap<String, ConditionValue>;     // the five settings of §5.6
  }
  pub(crate) const PACE_LIMIT_CM: f64 = 50.0;
  pub(crate) struct Best { pub index: usize, pub usable: usize }
  /// `points` has the values of every setting, in the order of the grid; at least one.
  pub(crate) fn best(points: &[Vec<Measure>]) -> Option<Best>;
  ```
  `scenes()` gives the fixed scenes: grid, others, the punch scene. The order of the grid: `hip_height` is
  the outermost loop, then `stiffness`, `max_up_force`, `max_side_force`, `max_upright_torque`.

- [ ] **Step 1: failing tests of the plan:** a small plan parses; the settings come in the order above and
  `damping` is `stiffness · damping_per_stiffness`; refused with the key in the text: an unknown key at
  any level, a version other than 1, an empty list of values or of `grid_scenes`, a value that is negative
  or not finite, the same value twice, `starts` 0, `first_start + starts` past `u32::MAX`, a scene listed
  twice, a scene path that is empty, absolute, has `..` or `\`. One value per setting gives one setting.
- [ ] **Step 2: failing tests of `best`,** `// AC: MP-08.4`, on made-up points: the lowest `helper_share` among
  those with `falls` 0, `broken_episodes` 0 and `pelvis_drift` below 50 wins; 50.0 is out; the first wins a
  tie; a point without `pelvis_drift` is not usable; with none usable the longest `measured_time` wins and
  `usable` is 0; no points give `None`.
- [ ] **Step 3: implement, checks, commit.**

---

### Task 7: Running the sweep

**Files:**
- Create: `src/sweep/run.rs`, `src/sweep/punches.rs`, `src/sweep/values.rs`
- Test: `tests/drive/sweep.rs`, `tests/drive/punches.rs`

**Interfaces:**
- Consumes: `Plan`, `Setting`, `best`, `Stage`, `episode::run`, `Track::layer_times`, `Totals`, `report`, `DETECTION`.
- Produces:
  ```rust
  pub struct Sweep { … }
  impl Sweep {
      /// Loads and checks everything the run needs; nothing is simulated.
      pub fn prepare(plan: Plan, root: &Path, data: &Path, settings: PhysicsSettings, commit: String) -> Result<Self, DriveError>;
      /// `<scene>.episode.msgpack` for every fixed scene.
      pub fn recording_names(&self) -> Vec<String>;
      /// `<punch scene>-<start>.strikes.json`, the start with at least three digits.
      pub fn report_names(&self) -> Vec<String>;
      /// `recordings` is the folder for the fixed scenes at the best setting.
      pub fn run(&self, recordings: Option<&Path>) -> Result<Outcome, DriveError>;
  }
  pub struct Outcome { pub values: Vec<Measure>, pub seeds: Vec<u64>, pub reports: Vec<(String, Strikes)>,
      pub best: Setting, pub usable: usize }
  ```

**What it runs** (§5.6): (1) every setting on every grid scene; (2) the punch scene at the best setting,
its **last** clip starting at each of the starts, `steps` cut so that the last step ends at or before the
end of that clip; the attempt is `part`, from the first step `n` with `(n+1)/60 ≥ full_from` to the last with
`(n+1)/60 ≤ full_to` (compare with 1e-9 s of tolerance); (3) every fixed scene at the best setting,
recorded when asked. The clip's own peak: an `Episode` of the punch clip as the only clip of the same
scene from step 0, its steps from `part_states` of the track at `(n+1)/60`, no contacts, no helper, and the
attempt between its blends' times (`from` + 0.25 s to the end − 0.25 s).

- [ ] **Step 1: failing tests of the punches** (`punches.rs`):
  - `// AC: MP-08.5` `a_hundred_starts_over_a_walk_give_a_hundred_reports`: starts 60 to 159 on flat ground; 100
    reports pass `strike::validate`, are named `…-060` to `…-159`, each has the one attempt of `right_hand`
    with the steps above, and at least 95 have a strike.
  - the attempt of a start at step 60 worked out by hand for the 1.2 s punch: steps 74 to 116.
  - the peak of the clip alone is the tip speed of the synthetic punch within 2 % and does not depend on
    the helper.
  - a doll that falls before the attempt gives a report without a strike and one missed attempt.
- [ ] **Step 2: failing tests of the sweep** (`sweep.rs`), a plan of 2 settings (0 N and 700 N up), 2 grid
  scenes of 2 s, 1 other scene and 3 starts, all `// AC: MP-08.4`:
  - every value of the table in §5.6 is there with its conditions: per setting without `scene`; per fixed
    scene with `scene` and the five settings; `scene` = `<punch scene>-starts` with `part` for
    `clip_peak_limb_speed` and `peak_limb_speed_share`; `usable_settings` without conditions,
    `best_helper_share` only when one is usable; a `Results` made of them passes `results::validate`.
  - one and four threads (`rayon::ThreadPoolBuilder`) give equal values, reports and recordings.
  - all settings at 0 N: `usable_settings` 0, no `best_helper_share`, and the rest is there.
  - all punches missed: no `peak_limb_speed_share`, `missed_attempts` 3.
  - the recordings are the fixed scenes, with the point as `conditions`.
  - `prepare` refuses before any step: a missing clip, a scene without `helper`, two scenes with one name,
    a scene name that is no plain file name, a punch scene with fewer than two clips, a `part` that is no
    striker, a shove of the punch scene that starts after the cut end.
- [ ] **Step 3: implement.** One `rayon` job per episode; keep only its `Totals` (and report); add up in the
  order of the jobs. Log the number of episodes, the best setting and how many were usable with `info`.
- [ ] **Step 4: checks, commit.**

---

### Task 8: `motion sweep` and the fixed scenes

**Files:**
- Create: `crates/motion-cli/src/commands/sweep.rs`, `crates/motion-cli/tests/sweep.rs`, `scenes/*.scene.ron`
  (ten), `scenes/r1.sweep.ron`, `scenes/pgs.sweep.ron`, `scenes/README.md`
- Modify: `crates/motion-cli/src/commands.rs`, `commands/files.rs` if a check is shared, `Cargo.toml`
- Test: also `crates/motion-drive/tests/drive/fixed_scenes.rs`, `tests/drive/real.rs`

**Interfaces:**
- Consumes: `Plan::parse`, `Sweep`, `files::{check_out, write_all, NewFile}`, `motion_provenance::of_process`.
- Produces: `motion sweep --plan <file> --out <file> [--data data] [--recordings <folder>]
  [--strikes <folder>] [--internal-pgs-iterations <n>]`, as in §5.6; run from the root of the repository.

- [ ] **Step 1: the scenes and plans,** exactly as the tables of §5.6, §5.7 and §5.8, each with a comment that
  says what it is and that the ten scenes and the grid do not change after the first full run. The
  helper: `hip_height` 0.95, `stiffness` 10000, `damping` 1000, `side_stiffness` 2000, `side_damping` 200,
  `upright_stiffness` 1000, `upright_damping` 20, `max_up_force` 500, `max_side_force` 400,
  `max_upright_torque` 400. Plans: `part` `right_hand`, `first_start` 60, `starts` 100.
- [ ] **Step 2: `fixed_scenes.rs`:** every scene loads, fits the human body and is what the table says
  (compare every key, the shoves number by number); both plans name the same ten scenes; `r1` has 120
  settings and `pgs` the one of §5.7; the only files in `scenes/` are these.
- [ ] **Step 3: failing tests of the binary** (`sweep.rs`) in a temporary git repository with a space in its
  path, holding the human body, synthetic clips below `data/`, short scenes and a small plan:
  - `// AC: MP-08.4` exit code 0; the file passes `results::load`, has `question` R1, the command, the commit
    and the values of the grid; `--recordings` and `--strikes` write the files of their names, which load.
  - `--internal-pgs-iterations 4` is in the physics of the file; 0 is a usage error.
  - refused before the first step with nothing written: an existing `--out`, recording or report (named),
    a missing clip (`motion fetch-clips` in the text), a plan with an unknown key, `--out` that is also a
    recording or a report.
  - a results file that cannot be written after the run leaves no recording and no report behind.
- [ ] **Step 4: implement** the command; `commands.rs` gets its line and arm.
- [ ] **Step 5: `real.rs`,** `#[ignore = "needs data"]`, the data folder from `MOTION_DATA` or `data`:
  `walk-flat` at its own helper stays up for 30 s with a helper share between 40 and 100 %; the chest of
  `walk-punch` needs the clamp away from the hit only; the peak of `cross_right` alone is 6.9 m/s ±0.3.
- [ ] **Step 6: checks, commit** scenes and command apart.

---

### Task 9: `motion measure` with clips, and without episodes

**Files:**
- Modify: `crates/motion-metrics/src/measure.rs`, `src/measure/episodes.rs`, `src/error.rs`, `README.md`,
  `crates/motion-cli/src/commands/measure.rs`
- Test: `crates/motion-metrics/tests/metrics/{measure.rs,measure_errors.rs}`, `crates/motion-cli/tests/measure.rs`

**Interfaces:**
- Consumes: `episode::{run, reference}`, `Stage::of_scene`.
- Produces:
  ```rust
  pub type SourceError = Box<dyn std::error::Error + Send + Sync>;
  pub enum Episodes<'a> {
      /// The files `*.episode.msgpack` of a folder.
      Folder(&'a Path),
      /// One episode per scene, made by the caller; it is called `<scene>.episode.msgpack`.
      Played(&'a dyn Fn(&Scene) -> Result<Episode, SourceError>),
  }
  pub struct Request<'a> { pub scenes: &'a [PathBuf], pub episodes: Episodes<'a>,
      /// The poses to compare an episode with; `None` for one without clips.
      pub reference: &'a dyn Fn(&Header) -> Result<Option<Reference>, SourceError>,
      pub commit: &'a str, pub reports: bool }
  ```
  New errors `MeasureError::Reference { file, error }` and `MeasureError::Played { scene, error }`, whose texts
  hold the inner chain. `Note::NoReference` and its test go. `motion-metrics` gains no dependency.

- [ ] **Step 1: failing tests of the library:** a supplied reference gives `joint_error` and `pelvis_drift`
  with the known answer of `metrics/joint_error.rs`; an episode for which it gives `None` has neither;
  its error names the episode; `Played` gives the values of the same episodes read from a folder, and a
  report is named after the scene; an error of `Played` names the scene; the checks of points hold for
  played episodes too.
- [ ] **Step 2: implement in the library.** One type for an episode whose header is known and whose steps
  come from a file or from memory; the rest of `run` does not know which.
- [ ] **Step 3: failing tests of the binary:** `--data <folder>` (default `data`); a recorded episode of a
  scene with synthetic clips gets `joint_error`; a clip whose hash differs is refused and nothing is
  written; without `--episodes` a scene is simulated with its own helper and measured, twice with equal
  values; `without_episodes_it_is_a_usage_error` goes, since the spec (§5.9) gives this a meaning; the
  other tests stay as they are.
- [ ] **Step 4: implement, checks, commit.**

---

### Task 10: What runs on the real clips (the session itself, not a subagent)

- [ ] **Step 1:** the ignored tests of `real.rs` and a full `motion sweep --plan scenes/r1.sweep.ron` in release
  into `runs/`, with recordings and reports. The scenes and the grid are fixed from here on.
- [ ] **Step 2:** replay the ten recordings, look at them, and write down what they look like, bad or good;
  the joint gaps and the sideways share beside it.
- [ ] **Step 3:** `scenes/pgs.sweep.ron` and `motion bench` with 1, 2, 4 and 8 internal iterations, one after
  the other with nothing else running, into `runs/`. The table of §5.7 for the PR comes from these files.
- [ ] **Step 4:** `docs/status.md`: the row, the Windows commands, and the decision on
  `internal_pgs_iterations` under "Needs Jann" with the table and the recommendation it supports.
- [ ] **Step 5:** the final review loop, the gate, `ac-trace`, the PR (`CLAUDE.md`).

After the PR and the decision are merged: `motion sweep --plan scenes/r1.sweep.ron --out
docs/results/r1.json` on `main`, in a `docs/` PR of its own (§5.7, step 5).
