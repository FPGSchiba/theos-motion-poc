# P03 Clip Pipeline Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** real BVH motion becomes clips that fit our body, one sampler plays them, and
`motion fetch-clips` makes the walk and the punch in `data/` with their licence rows.

**Architecture:** `motion-clips` (sampler, part states, placing; small, no network) and
`motion-import` (BVH, joint map, retargeting, clip list, licences, download, kinematic check).
`motion-cli` only parses arguments and prints. All state is in files; every value is immutable.

**Tech Stack:** Rust 1.99.1, `glam` 0.33 (`f64` types), `libm` 0.2, `baozi-format-bvh` `=0.2.2`,
`ureq` 3.6 with `rustls` on `ring`, `zip` 9.10 (deflate only), `sha2`, `ron`, `pulldown-cmark`, `time`.

**Spec:** `docs/specs/phases/P03-clip-pipeline.md` (called "the spec" below; §n means its section n).

## Files and areas this phase touches

- New: `crates/motion-clips/**`, `crates/motion-import/**`, `clips/clips.ron`,
  `clips/accad-male2.map.ron`, `crates/motion-cli/src/commands/fetch_clips.rs`
- Changed: `Cargo.toml` (dependencies only), `Cargo.lock`, `data/LICENSES.md` (by the command),
  one enum line in `crates/motion-cli`, `docs/status.md`
- Protected paths: none on this branch. §5.4 is PR #17 (`docs/part-poses`).
- From others: `motion-cli` skeleton (P04), `bodies/human.body.ron` (P02). Only Task 8 needs them.
  Task 1 needs #17; until it is merged, its branch is merged into this one.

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

**MP-03 Clip pipeline**
- MP-03.1 A BVH file imports into a clip of the P01 format; a malformed file gives a typed error
  that names the line.
- MP-03.2 Retargeting maps a clip to a body file by a joint map, copies local rotations, and scales
  root motion by leg length.
- MP-03.3 The sampler gives target angles **and** target angular velocities for any time,
  interpolated, with looping for cyclic clips.
- MP-03.4 `motion fetch-clips` downloads or converts the clips named in a list into `data/` and adds
  their entries to `data/LICENSES.md`; it refuses a clip whose licence id is on the G8 list.
- MP-03.5 One walk clip and one punch clip from an allowed source play kinematically on the human
  body (positions only, no motors) and pass the clip validator.

## Rules for every task

- TDD: the failing test first. Every test that proves a criterion has `// AC: <id>` directly above it.
- `cargo fmt --all`, `cargo clippy -p <crate> --all-targets --locked -- -D warnings` and
  `cargo nextest run -p <crate> --locked` pass before the commit. Clippy is pedantic; no `allow`; no
  `unwrap`, `expect`, `panic` or `print` outside tests; a justified exception is `#[expect(…, reason)]`.
- Files stay below about 400 lines, one job each. Public items are documented. Library errors are
  `thiserror` enums. Values are built new, not changed in place, where that is no detour.
- **Maths:** `glam`'s `DQuat`, `DVec3` in `f64`, with the features of decision 1. Every sine, cosine,
  arc function and so on comes from the crate `libm` (`libm::sin`, …), never from `f64::sin` or a
  `glam` function that uses one (`from_rotation_x`, `from_axis_angle`, `to_scaled_axis`, `slerp`,
  `angle_between`). `+ - * /` and `sqrt` are the same on every machine. `f32` only at the edges.
- Fixtures are synthetic and say so. Tests need no network and no motion data.
- Commits: Conventional Commits, scope `clips`, footers `Refs: <ACs>`, `Phase: P03`, then
  `Co-Authored-By: Claude Code <noreply@anthropic.com>`. Never push; never touch protected paths
  (`docs/**` but plans and status, `gate/**`, `xtask/**`, `crates/motion-formats/**`, `deny.toml`).

## Decisions of this plan

1. **`glam` in `f64`, asking only for features Rapier already has on** (`f64`, `nostd-libm`), and
   `libm` called directly. Cargo joins features across the workspace, so a maths feature of ours
   (`libm`, `fast-math`) would change what Rapier computes. `std` is on through Rapier itself, so
   `glam`'s own functions with sines use the system's: ours never call them. A test in `motion-clips`
   checks with `cargo_metadata` that no crate of ours asks for `std`, `libm`, `fast-math` or the
   default features of `glam`. `f64` types have no SIMD that differs per processor.
2. **Root position channels replace `OFFSET`.** ACCAD's root has the place in both; adding them would
   put the pelvis at 1.87 m. The BVH crate adds them, so the import takes the offset off again. A
   bone that is not the root may have position channels only if they stay at 0 or at its `OFFSET`.
3. **A gap above 6° also counts for the root's rotation** when a loop is closed. After closing, joint
   rotations are made reachable once more, since a two-axis joint can leave its axes by it.
4. **The sampler takes frame 0 for the closing frame** of a cyclic clip: they are the same within
   1e-3, and the seam then has no jump. For the root it uses frame 0 moved by the cycle.
5. **`data/<source>/`** is named after the map file: `clips/accad-male2.map.ron` → `accad-male2`.
   Without `member` the BVH is stored as `<name>.bvh`.
6. **No bypass of HTTPS is shipped:** the switch for a local server exists under `#[cfg(test)]` only,
   so the download tests are unit tests of `motion-import`.
7. **`ring`** as the crypto of `rustls`, not `aws-lc-rs`: a smaller build. Probed with `cargo deny`.

## Review Focus

- `data/` is a link to a shared folder, or a run was killed and left `.part` files: the next run
  works and leaves none (Task 7).
- The clip list names one clip twice, or two clips that would write the same file with different
  content: refused before any download (Task 6).
- A BVH with old Mac or Windows line ends, a BOM, or blank lines between frames: the named line is
  still the right one in an editor (Task 3).
- A clip list or map with a typing error: the message names file, line and key (Tasks 4 and 6).
- The body changed since the clips were made: `fetch-clips` makes them again without a download, and
  the sampler refuses the old ones (Tasks 2 and 7).

---

### Task 1: `motion-clips`: rotation vectors and the sampler

**Files:** Create `crates/motion-clips/{Cargo.toml,README.md}`, `src/{lib,error,rotation,curve,sampler,pose}.rs`,
`tests/sampler.rs`, `tests/fixtures/standin.body.ron`. Modify `Cargo.toml` (`[workspace.dependencies]`:
`glam = { version = "0.33", default-features = false, features = ["f64", "nostd-libm"] }`, exactly these (decision 1), `libm = "0.2"`,
`motion-clips = { path = … }`), `Cargo.lock`.

**Consumes:** `motion_formats::{clip, body, angles, episode::Target}`. **Produces:**

```rust
// error.rs
pub enum ClipError { Format(FormatError), NoClip, StartsPastEnd { from: f64, duration: f64 }, Rate, Kinematics(KinematicsError) }
// rotation.rs — pub, used by motion-import too
pub fn exp(vector: DVec3) -> DQuat;                 // rotation vector (rad) → rotation
pub fn log(q: DQuat) -> DVec3;                      // shortest way, length ≤ π; q and -q alike
pub fn angle(q: DQuat) -> f64;                      // length of log
pub fn about_y(angle: f64) -> DQuat;
pub fn yaw(q: DQuat) -> f64;                        // twist about Y: 2·atan2(y, w), in (-π, π]
pub fn quat(q: [f32; 4]) -> DQuat;                  // normalised;   pub fn array(q: DQuat) -> [f32; 4]
// pose.rs
pub struct Pose { pub root: RootState, pub joints: Vec<JointState> }     // joints in body.joints order
pub struct RootState { pub position: [f32; 3], pub rotation: [f32; 4], pub velocity: [f32; 3], pub angular_velocity: [f32; 3] }
pub struct JointState { pub rotation: [f32; 4], pub angular_velocity: [f32; 3] } // joint frame, parent's side
impl Pose { pub fn targets(&self, body: &Body) -> Vec<Target>; }          // axis order of the contract
// sampler.rs
impl ClipSampler { pub fn new(&Clip, &Body) -> Result<Self, ClipError>;   // clip::validate, then check_with_body
    pub fn sample(&self, seconds: f64) -> Option<Pose>;  pub fn sample_held(&self, seconds: f64) -> Pose;
    pub fn duration(&self) -> f64;  pub fn is_cyclic(&self) -> bool; }
```

**The curve** (§5.3), with `h = 1/rate`, `u` in [0, 1] and `d_k = log(inv(q_k)·q_{k+1})`:
- Position: cubic Hermite with frame velocities `v_k = (p_{k+1} - p_{k-1}) / 2h`; at an open end the
  velocity of the one interval.
- Rotation: `q(u) = q_k · exp(r(u))`, `r` cubic Hermite from 0 to `d_k`. Angular velocity in the own
  frame of `q_k` is `w_k = (d_{k-1} + d_k) / 2h`, at an open end `d / h`. Slopes over `u`: `r'(0) = h·w_k`,
  `r'(1) = h·J⁻¹(d_k)·w_{k+1}`. Own angular velocity at `u` is `J(r)·r'(u) / h`, where
  `J(r) = 1 - (1-cos θ)/θ² [r]× + (θ-sin θ)/θ³ [r]×²` and
  `J⁻¹(r) = 1 + ½[r]× + (1/θ² - (1+cos θ)/(2θ sin θ)) [r]×²`; series below θ = 1e-4 (`1/12` for the last).
  Turned by `q(u)` it is in the parent's axes; for a joint then by `inv(frame)` into the joint frame.
- Cycle `n`: `T^n` applied to the pose within the cycle, `T` = turn by `θ = yaw(last · inv(first))` and
  move `d = p_last - Ry(θ)·p_first` with `d.y = 0`. The move of `n` cycles is
  `Ry((n-1)θ/2)·d · sin(nθ/2)/sin(θ/2)`, and `n·d` when `|sin(θ/2)| < 1e-12`. Never a loop over cycles.
- `sample`: `None` for NaN, below 0, and past `duration + 1e-6` when not cyclic; within the tolerance
  the last frame. `sample_held`: outside, the pose of the nearest end with all velocities 0; NaN counts
  as the start. A missing track is the identity.

- [ ] **Step 1:** Write `standin.body.ron`: P02 spec §5 as it stands (15 parts, 14 joints, 32 axes,
  limits in rad, damping = stiffness/10, name `human`), with a comment that it is a stand-in for tests.
  `tests/sampler.rs` checks 15 parts, 14 joints, 32 axes, and that it loads.
- [ ] **Step 2:** Failing unit tests of `rotation`: `log(exp(v)) = v` within 1e-12 for lengths 0, 1e-9,
  1e-3, 1, 3.1; `log(-q) = log(q)`; `log(identity) = 0`; a half turn has length π; `yaw(about_y(a)) = a`.
- [ ] **Step 3:** Failing tests of the sampler (`// AC: MP-03.3`), with clips built in code on the
  stand-in body: at every frame the rotation and position are the frame's within 1e-6; an elbow
  turning at 2 rad/s and a root moving at 1.5 m/s give these values at every time, with
  `targets` giving `angle = 2·t` and `velocity = 2` on that axis and 0 elsewhere; angular velocity against the numeric derivative
  (step 1e-5 s, tolerance 1e-3 rad/s) on a clip whose three-axis joints and root wobble by different sines, away from and across
  frames, also for a joint with a `frame`; velocity continuous across every frame and across the seam
  (difference below 1e-3 at ±1e-7 s); a frame sequence with alternating quaternion signs equals the one
  without; a joint track whose rotations pass 180° in small steps has no jump; one cycle later the
  pose is the same but moved and turned; 1,000 cycles with a turn of 0.2 rad per cycle equal the
  transform applied 1,000 times within 1 mm; 2-frame clips, cyclic and not; at the end `Some`, at end +
  0.5 µs `Some`, at end + 2 µs `None`, at -1e-9 and NaN `None`; `sample_held` there gives the end pose and
  zeros; a clip for another body and an invalid clip are `ClipError::Format`; `ClipSampler: Send + Sync`.
- [ ] **Step 4:** The test of decision 1 (`tests/glam_features.rs`): over the workspace members' own
  dependencies named `glam`, `uses_default_features` is false and no feature is `std`, `libm` or `fast-math`.
- [ ] **Step 5:** See them fail, implement, see them pass. Commit `feat(clips): add the clip sampler`.

### Task 2: `motion-clips`: part states and placing a clip in a scene

**Files:** Create `src/{parts,placing}.rs`, `tests/{parts,placing}.rs`.

**Consumes:** Task 1, `kinematics::part_poses`, `scene::{Scene, SceneClip}`, `episode::PartState`. **Produces:**

```rust
pub fn part_states(body: &Body, pose: &Pose) -> Result<Vec<PartState>, ClipError>;   // body.parts order
pub struct PlacedClip { … }
impl PlacedClip {
    /// Places the first clip of `scene`; `step_seconds` is the length of a physics step.
    pub fn first(sampler: Arc<ClipSampler>, scene: &Scene, step_seconds: f64) -> Result<Self, ClipError>;
    pub fn sample(&self, seconds: f64) -> Option<Pose>;     // episode time
    pub fn sample_held(&self, seconds: f64) -> Pose;
}
```

A part's angular velocity is the parent's plus the joint's (turned into the world by parent rotation
and joint frame); its velocity follows the anchor: `v_p + ω_p × (a - x_p) + ω_c × (x_c - a)`. Placing:
clip time `from + (t - start_step·step_seconds)`; the root's position, rotation and velocities turned by
`yaw`; one sideways move so that the pelvis at `from` is above `position`; height unchanged.

- [ ] **Step 1:** Failing tests. `// AC: MP-03.5`: `part_states` positions equal `part_poses`; velocities
  equal the numeric derivative of two samples 1e-4 s apart, within 1e-2, for the wobbling clip, with
  joints listed child first, and with a joint `frame`; a spinning root gives the hand `ω × r`.
  `// AC: MP-03.3`: `first` at `t = 0` has the pelvis above `position` for `from = 0.3`, `yaw = 1`; the
  walking direction is turned by `yaw`; the clip's own heading stays; velocities are turned too; `from` at the end and past it is
  `StartsPastEnd` for a one-shot clip and fine for a cyclic one; a scene without clips is `NoClip`;
  a step length of 0, negative or NaN is `Rate`.
- [ ] **Step 2:** Fail, implement, pass. Commit `feat(clips): add part states and placing in a scene`.

### Task 3: `motion-import`: BVH import

**Files:** Create `crates/motion-import/{Cargo.toml,README.md}`, `src/{lib,bvh}.rs`, `src/bvh/{error,lines,convert}.rs`,
`tests/import/{main,bvh}.rs`. Modify `Cargo.toml` (`baozi-format-bvh`, `baozi-import`, `baozi-core`, all
`=0.2.2`; `motion-import` path).

**Consumes:** `motion_clips::rotation`, `motion_formats::clip`. **Produces:**

```rust
pub struct ImportOptions { pub name: String, pub source: Source, pub unit: f64 }   // metres per file unit
pub fn import(bytes: &[u8], options: &ImportOptions) -> Result<Clip, ImportError>;
#[non_exhaustive] pub enum ImportError {
    Malformed { line: usize, message: String },          // whatever the parser refuses
    SecondRoot { line: usize }, MovingBone { line: usize, bone: String },
    TooFewFrames { line: usize, frames: usize },         // the line of `Frames:`
    Unit, Reader(String), Format(FormatError) }
```

`import` takes bytes, not `&str` as in §5.1, so that text that is not UTF-8 gets its line too. The
parser: `Importer::new(registry).with_mode(ImportMode::Strict).read_bytes("clip.bvh", bytes)`; its error has
`location()` with a line or a byte range. Joints are the nodes with a rotation channel; "End Site"
nodes have none. Angles come as X, Y, Z in rad with an `EulerOrder`; the rotation is the product in
channel order, `R(first)·R(second)·R(third)`, from `libm`. Lines are counted from 1; past the end counts
as the last line. Rate: frames - 1 over the duration, rounded to a whole number when within 0.1 %.

- [ ] **Step 1:** Failing tests (`// AC: MP-03.1`), synthetic BVH text in the test: known angles in the orders
  ZXY and XYZ give the hand-computed quaternions; offsets and root positions times `unit`; a root
  `OFFSET` that repeats the first position is not added; no end site among the bones; frame time
  0.0333333 → 30, 0.0083333 → 120, 0.04 → 25, 0.03 → 33.333; CRLF, a BOM and blank lines between
  frames load; the result passes `clip::validate`.
- [ ] **Step 2:** One failing test per malformed input, each asserting variant **and line**: short row,
  missing frame, extra frame, extra value, NaN, `1.2.3`, unknown channel, missing `}`, duplicate name,
  frame time 0, empty file, bytes that are not UTF-8, second root, moving non-root bone (line of the first row that moves), one frame; the
  same short row with CRLF and with a blank line before it. A bone whose position channels stay at 0 or at its
  `OFFSET` loads.
- [ ] **Step 3:** Fail, implement, pass; `cargo deny --locked check`. Commit `feat(clips): import BVH files`.

### Task 4: Joint map and retargeting

**Files:** Create `src/{map,retarget,ron_file}.rs`, `src/retarget/legs.rs`, `tests/import/{map,retarget,support}.rs`,
`clips/accad-male2.map.ron` (the values of §5.2, copied exactly; left and right hand like the forearms).

**Produces:**

```rust
// ron_file.rs, pub(crate): fn read<T: DeserializeOwned>(text) -> Result<T, FileError>; FileError { line, path, message }
pub struct JointMap { pub version: u32, pub ankle_height: f64, pub parts: Vec<PartMap> }   // RON, unknown keys refused, version 1
pub struct PartMap { pub part: String, pub bone: String, pub x: [f64; 3], pub y: [f64; 3] }
impl JointMap { pub fn load(text: &str) -> Result<Self, MapError>; }
pub fn retarget(clip: &Clip, map: &JointMap, body: &Body) -> Result<Retargeted, RetargetError>;
pub struct Retargeted { pub clip: Clip, pub dropped: Vec<JointDrop> }   // body.joints order
pub struct JointDrop { pub joint: String, pub degrees: f64 }            // the most in any frame
```

Rules of §5.2. `C` has the columns `x`, `y`, `x × y` after making `y` square to `x` exactly; part world
rotation = bone world rotation · `C`. A joint's rotation goes through `angles::reachable_rotation`. Legs: a
part with the role `Foot`; its chain of joints up to the pelvis gives hip (the top joint) to ankle; the
leg length is the sum of the distances between consecutive anchors, for the source between the bones
of the same parts in its rest skeleton; mean over the feet. `RetargetError::NoLegs` without a foot or
with a length of 0. Height added: body ankle height at rest - scale · `ankle_height`. The clip's skeleton is
the body's (parts in order parent before child, offsets as `check_with_body` wants), `body` is set, `source`, `rate`
and `cyclic` stay. The result passes `validate` and `check_with_body` before it is returned.

- [ ] **Step 1:** Failing tests of the map: loads; unknown key, wrong version, `x`·`y` off by 2°, zero
  vector, NaN, part twice → error naming the part or the line; with a body and clip: part missing,
  unknown part, bone not in the clip. The committed ACCAD map loads and covers every part of the stand-in.
- [ ] **Step 2:** Failing tests of retargeting (`// AC: MP-03.2`), BVH text built from the stand-in body: a source in our
  T-pose with identity axes gives the same local rotations within 1e-6; the same motion in a source with a bent
  zero pose and turned bone axes, with its map, gives the same clip within 1e-4; a collarbone between
  chest and arm is folded into the shoulder; elbow bend 0.8 plus forearm twist 0.5 keeps an
  elbow about Y only and reports the drop; source legs twice as long give half the root motion; standing at
  `ankle_height` puts the ankle at the body's rest height within 1 mm; the hip centre, not the pelvis, follows
  the source when the pelvis tilts; rotations with local turns of 180° work; a body without feet → `NoLegs`.
- [ ] **Step 3:** Fail, implement, pass. Commit `feat(clips): retarget clips by a joint map`.

### Task 5: Cutting, closing a loop, heading, and the kinematic check

**Files:** Create `src/{shape,play}.rs`, `tests/import/{shape,play,same_everywhere}.rs`.

**Produces:**

```rust
// shape.rs
pub enum Play { Cycle, Once { heading: f64 } }                      // heading in degrees about Y
pub fn cut(clip: &Clip, first: Option<usize>, last: Option<usize>) -> Result<Clip, ShapeError>;  // both included
pub fn place(clip: &Clip, body: &Body, play: &Play) -> Result<Clip, ShapeError>;
pub enum ShapeError { Range { … }, JointGap { joint: String, degrees: f64 }, HeightGap { metres: f64 }, NoWay, Format(FormatError) }
// play.rs
pub fn play(clip: &Clip, body: &Body) -> Result<Report, PlayError>;
pub struct Report { pub beyond_limits: Vec<JointExcess>, pub foot_low: f64, pub foot_high: f64, pub strikers: Vec<StrikerSpeed> }
pub struct JointExcess { pub joint: String, pub degrees: f64 }   pub struct StrikerSpeed { pub part: String, pub speed: f64 }
```

`place` with `Cycle`: refuses a gap above 6° (joints and root) or 3 cm; for frame `k` of `n` and `s = k/n`, joints
`q·exp(s·log(inv(q_n)·q_0))`, root rotation `exp(s·log(q_0·inv(q_n)))·q`, height plus `s·(y_0 - y_n)`; joints made reachable again; the
closing frame's joints copied from frame 0; turned about Y so that one cycle moves along +Z (`NoWay` below 1 cm); `cyclic`
true. `Once`: turned so that the direction at `heading` (0 is +Z, 90 is +X) becomes +Z. Both: moved so that frame 0 has the pelvis above
the origin. `play` steps at 1/60 s from 0 (three cycles when cyclic) with the sampler and `part_states`; an error for a
value that is not finite. Limits are measured as `2·atan2(q_i, w)` in the joint's frame. `foot_low` and
`foot_high` are the least and the greatest height of the lowest point of the lower foot.

- [ ] **Step 1:** Failing tests: `cut` ranges, whole clip, `last` past the end, 1 frame, first > last. `// AC: MP-03.5`: a
  nearly closed synthetic walk (gaps of 3° and 1 cm, drifting 5° in heading and sideways) comes out
  valid as cyclic, straight along +Z, starting above the origin; gaps of 7° in a joint, 7° in the root's rotation, 4 cm → refused with the
  joint's name; a two-axis wrist stays on its axes; `Once` with 90 turns +X to +Z, velocities included.
- [ ] **Step 2:** Failing tests of `play` (`// AC: MP-03.5`): a synthetic walk and punch as BVH go through
  import, retarget, `cut`, `place`, `play` on the stand-in; known report values: a hand on a straight arm spinning at 3 rad/s about
  the shoulder has speed `3·r`; an elbow 10° beyond its limit is reported as 10; the foot's lowest point of a tilted box; a cyclic clip
  covers three cycles.
- [ ] **Step 3:** `same_everywhere`: the SHA-256 of the saved clip of that synthetic walk equals a constant in the test,
  with a comment that a difference between systems is the fault it looks for (§5.6).
- [ ] **Step 4:** Fail, implement, pass. Commit `feat(clips): cut, close and check clips`.

### Task 6: Clip list, licences, licence table

**Files:** Create `src/{list,licence,table}.rs`, unit tests beside them. Modify `Cargo.toml` if needed.

**Produces:**

```rust
pub struct ClipList { pub version: u32, pub body: String, pub clips: Vec<ClipEntry> }   // RON; paths from the repo root
pub struct ClipEntry { name, title, author, url, licence, sha256: String, member: Option<String>, unit: f64, map: String,
                       first: Option<usize>, last: Option<usize>, play: Play }
impl ClipList { pub fn load(text: &str) -> Result<Self, ListError>; }
pub fn allowed(entry: &ClipEntry) -> Result<&'static str, LicenceError>;   // the id as SPDX writes it
pub enum LicenceError { NonCommercial, NoDerivatives, Unknown, Banned { name: &'static str } }
pub struct Row { pub file: String, pub source: String, pub url: String, pub licence: String, pub fetched: String, pub sha256: String }
impl LicenceTable { pub fn parse(text: &str) -> Result<Self, TableError>; pub fn row(&self, file: &str) -> Option<Row>;
                    pub fn with(&self, row: &Row) -> Self; pub fn text(&self) -> &str; }
```

Names of clips: `[a-z0-9_]+`, unique. The file name of a member: `[A-Za-z0-9._-]+`, not starting with a dot, ending in `.bvh`. Two entries with the
same stored file must have the same `url`, `sha256` and `member`. `sha256`: 64 hex digits. Texts are not empty and have no line break. Licences (§5.5):
allowed `CC0-1.0`, `CC-BY-3.0`, `CC-BY-4.0`, `LicenseRef-Own`, compared without case. An id with a part `NC` or `ND` → its own error. The G8 names in
id, title, author or address, without case: containing `lafan`, `bandai`, `mixamo`, `actorcore`, `hiphi`, or having the word `amass` or `cmu`
(words end at anything but letters and digits). The table is found with `pulldown-cmark` by its header; a changed row replaces its bytes, a new
one follows the last row; every other byte stays; `|` is written `\|`; paths with `/`, in backticks.

- [ ] **Step 1:** Failing tests: the list loads; each rule above has one refusal that names the clip and key; unknown key names its line. `// AC: MP-03.4`: every
  allowed id passes; `CC-BY-NC-4.0`, `cc-by-nd-4.0`, `CC-BY-NC-SA-3.0`, `MIT`, empty, and each G8 name as id, in the title, author and address are
  refused; "Amassed steps" is not. Table: add to the empty committed table, replace, same row → same text, a title with `|`, a table without a final newline, a hand-edited row with odd spacing and
  other column order stay as they are, text after the table stays, no table → error; the result passes `xtask::checks::data_licences::check` (dev-dependency on `xtask`).
- [ ] **Step 2:** Fail, implement, pass. Commit `feat(clips): add the clip list and the licence table`.

### Task 7: Download and the whole run

**Files:** Create `src/{download,store,fetch}.rs`, `src/fetch/tests.rs`, `src/download/tests.rs`. Modify `Cargo.toml`: `ureq = { version = "3.6", default-features = false,
features = ["rustls-no-provider", "rustls-webpki-roots"] }`, `rustls = { version = "0.23", default-features = false, features = ["ring", "std", "tls12"] }`,
`zip = { version = "9.10", default-features = false, features = ["deflate-flate2"] }`, `flate2 = "1"`, `time = "0.3"`.

**Produces:**

```rust
pub struct FetchPaths { pub root: PathBuf, pub list: PathBuf, pub data: PathBuf }   // body and maps are read below root
pub fn fetch_clips(paths: &FetchPaths) -> Result<Summary, FetchError>;             // FetchError: nothing could start
pub struct Summary { pub clips: Vec<Outcome> }                                      // impl: pub fn failed(&self) -> bool
pub struct Outcome { pub name: String, pub result: Result<Fetched, ClipFailure> }
pub struct Fetched { pub downloaded: bool, pub written: bool, pub dropped: Vec<JointDrop>, pub report: Report }
```

The run is §5.5: every licence is checked before the first request; one download serves all entries with the same `url` and
hash; `https_only(true)` (ureq checks it at every redirect), global timeout 10 minutes, connect timeout 30 s, at most 100 MB (`Body::with_config().limit`), SHA-256 before the zip is opened;
a member is read through `take(100 MB + 1)`. A stored BVH is used when its row has the same `url` and the file has the row's hash. Writing: `<name>.part` beside the target,
`sync_all`, rename; the table last. A file whose bytes are the same is not written and its row keeps the date. A failed clip changes nothing. The clip's `source.file` is the BVH's path below `data/`.
Source column: `<title>, <author>`, for clip files with `, retargeted` after it.

- [ ] **Step 1:** Failing unit tests with a `std::net::TcpListener` server that counts requests (`// AC: MP-03.4`): a zip with a synthetic BVH → BVH, clip and two rows,
  and `data_licences::run` passes on a temporary git repository; a second run makes no request and changes no byte; a changed body makes the clip again without a request; a deleted or changed
  BVH is fetched again; two clips of one zip → one request; wrong hash, missing member, body too large (limit lowered in the test), server error 500, refused licence (0 requests) → that clip
  fails, files and table stay, the other clip succeeds, `failed()` is true; a member called `../x.bvh` cannot be named; plain `http` with the shipped settings is refused; a left-over `.part` file is gone after the run; on Unix
  `data` as a link to a folder works; paths in table and clip have `/`.
- [ ] **Step 2:** Fail, implement, pass; `cargo deny --locked check`. Commit `feat(clips): fetch clips into data`.

### Task 8: The command and the real clips (needs P02's body and P04's `motion-cli` on `main`)

**Files:** Create `crates/motion-cli/src/commands/fetch_clips.rs`, `clips/clips.ron`, `crates/motion-import/tests/real.rs`. Modify the enum of commands, the `Cargo.toml` of `motion-cli`,
`data/LICENSES.md` (by the command), `docs/status.md`.

- [ ] **Step 1:** Merge `origin/main`. Compare parts, joints and axes of `bodies/human.body.ron` with the stand-in in a test (`// AC: MP-03.5`), and run the synthetic path of Task 5 on the real body.
- [ ] **Step 2:** Test of the binary: `motion fetch-clips --list <refused licence>` ends with an error that names clip and reason, without a request; `--help` names `--list` (default `clips/clips.ron`) and `--data` (default `data`).
- [ ] **Step 3:** Implement the command: prints per clip what was downloaded, dropped degrees per joint, degrees beyond limits, foot heights and striker speeds; exit code not 0 when a clip failed.
- [ ] **Step 4:** `tests/real.rs`, `#[ignore = "needs the ACCAD Male 2 files; set ACCAD_MALE2 to their folder"]`: derives the map again from the files: elbow and knee bend axes over five clips, bone directions,
  ankle height of `Male2_A1_Stand`, each within 3° and 5 mm of the committed map. Run it; correct the map where it disagrees and say so in the ledger.
- [ ] **Step 5:** Write `clips/clips.ron` (§5.5). Measure the heading of the punch: the level direction of the right fist's velocity at its peak speed, by an ignored test in `real.rs` that prints it and compares it with the list. Run
  `motion fetch-clips` twice, then `cargo xtask data-licences`. Compare with §3.2: right fist peak speed about 7.5 m/s, elbow drop up to about 51°.
- [ ] **Step 6:** Commit `feat(clips): add motion fetch-clips and the first two clips` with `data/LICENSES.md`, never the data.
