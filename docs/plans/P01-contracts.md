# P01 Contracts Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the seven shared formats as Rust types with validators in `crates/motion-formats`, a page
and an example each in `docs/contracts/`, and the gate check `results`.

**Architecture:** one library crate, one module per format with `load`, `save` and `validate` (the
episode has a streaming writer and reader). Every file is read twice: first its `format` and
`version`, then the whole. Validators collect every broken rule as `Problem { path, message }`.
xtask uses the crate for its check `results`.

**Tech Stack:** Rust 1.99.1, `serde`, `serde_json`, `ron` 0.12.3, `rmp-serde` 1.3.1,
`serde_path_to_error` 0.1.20, `thiserror`; `rapier3d` `=0.36.1` as a dev-dependency only.

**Spec:** `docs/specs/phases/P01-contracts.md` (called "the spec" below; §n means its section n).

## Files and areas this phase touches

- New: `crates/motion-formats/**`, `docs/contracts/*.md`, `docs/contracts/examples/*`,
  `xtask/src/checks/results.rs`, `xtask/tests/results.rs`
- Changed: `Cargo.toml` (dependencies only), `Cargo.lock`, `.gitattributes`, `docs/gate.md`,
  `gate/code-paths.toml`, `gate/protected-paths.toml`, `.github/actions/{setup,xtask}/action.yml`,
  `xtask/**`, `docs/status.md`
- The protected ones among them are allowed on this branch: Jann's instruction, spec §7, umbrella P01.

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

**MP-01 Contracts**
- MP-01.1 Body file: a versioned RON format for a doll (parts, shapes, masses, joints, axes, limits,
  motor gains, roles such as foot or striker). A validator rejects a file with an unknown key, a
  joint that names a missing part, a non-positive mass or a limit outside ±π, and names the key.
- MP-01.2 Clip: a versioned format for joint rotations and root motion over time at a fixed rate,
  with its source and licence id. A validator rejects a clip whose joints are not in its skeleton.
- MP-01.3 Observation and action layout: a versioned description of every input and output of a
  policy, by name, size and units, exported as JSON. A test fails when the layout changes without a
  new version.
- MP-01.4 Episode record: a versioned format for one episode (per step: body states, motor targets,
  helper force, contacts, rewards), written and read back without loss.
- MP-01.5 Strike report: a versioned format for what a limb did at its speed peak (world velocity,
  velocity relative to the pelvis, change of momentum over a window, shoulder-to-tip direction,
  helper share at that moment, step).
- MP-01.6 Test scene: a versioned format for a fixed scene (body, ground, start pose, shove
  schedule, clip, seed, duration).
- MP-01.7 Results file: a versioned JSON format with the command, git commit, machine, Rapier
  version, physics settings and the measured values; `cargo xtask results-check` fails for a file in
  `docs/results/` that does not validate.
- MP-01.8 Every contract has an example file in `docs/contracts/examples/` that its validator
  accepts, and a test for each rejection it names.

**Rules for every task**

- Tests first. A test that proves an AC has `// AC: MP-01.n` directly above `#[test]`; every
  rejection test also names MP-01.8.
- Library code: no `unwrap`, `expect`, `panic`, `print`, `allow`; every public item documented;
  clippy pedantic is an error. Files below 400 lines where possible.
- Messages of `Problem` are fixed text of ours: they never repeat a value from the file.
- Every float outside an episode's steps and start state must be finite. "Positive" and "not
  negative" checks also fail for NaN and infinity.
- Names are non-empty and unique within their list. The path of a duplicate is the later entry's.
- Paths in problems name enum variants as the parser does: `parts[0].shape.Capsule.radius`,
  `ground.Bumpy.cell`, `physics.rapier.gravity`.
- No path assumptions of one OS; tests find files from `env!("CARGO_MANIFEST_DIR")`.
- Commits: `feat(contracts): …` (or `gate`, `xtask`, `docs` scope), at most 72 characters, footers
  `Refs: MP-01.n`, `Phase: P01`, `Co-Authored-By: Claude Code <noreply@anthropic.com>`.
- Before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo nextest run -p motion-formats --locked` (and `-p xtask` when xtask changed),
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`.
- Physical units, conventions and field lists are in §5 and §6; the implementer reads the section
  of the format, which is binding together with the task.

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. `limits` and `motor` of a joint axis are structs with named keys: `(min, max)` and
   `(stiffness, damping, max_torque)`; `gravity`, `force`, `position` are plain vectors.
2. The records of an episode are externally tagged maps: `{"header": {…}}`, `{"step": {…}}`,
   `{"end": {…}}`.
3. `FormatError` has two more variants than §5.2 names, for streams: `Io` and `Incomplete`.
4. A UTF-8 BOM at the start of a text file is skipped.
5. A bumpy ground has at most 4096 cells along a side, so a small file cannot ask for terabytes.
6. A layout's name consists of `a-z`, `0-9`, `-`, `_`, because it becomes a file name.
7. Strike reports name parts by name, as scenes do, so that a report can be read alone.
8. The `offset` of a skeleton's root is its position in the rest pose measured from the origin; a
   retargeted clip has every part of the body in its skeleton, and its root's offset is the
   pelvis's centre.
9. Rules the formats imply but §6 does not list are checked too, each on its page and with a test:
   an attempt whose last step is before its first; a strike in the first `window` steps; a commit
   in an episode header that is not 40 hex digits; physics `features` not sorted or listed twice; a
   `file` of a clip's source that is not a plain relative path.

## Review Focus

- A key given twice inside `conditions`, where a map type would silently keep the last: rejected
  (Task 5).
- A bumpy ground whose size and cell give a grid that does not fit into memory: rejected, and
  `heights` never allocates it (Task 4).
- A file written on Windows, with BOM and CRLF: loads like any other (Task 1).
- A layout name such as `../x`: rejected, nothing is written outside the folder (Task 6).
- An episode cut inside the header, or that holds a second episode: an error, never a complete
  episode (Task 7).

---

### Task 1: The crate and what every format shares

**Files:**
- Create: `crates/motion-formats/{Cargo.toml,README.md}`, `src/{lib,error,envelope,text,checks}.rs`
- Modify: `Cargo.toml` (`[workspace.dependencies]`: `ron = "0.12.3"`, `rmp-serde = "1.3.1"`,
  `serde_path_to_error = "0.1.20"`, `motion-formats = { path = "crates/motion-formats" }`),
  `Cargo.lock`, `.gitattributes` (add the line `*.msgpack -text`)

**Interfaces — produces:**

```rust
// error.rs
pub struct Problem { pub path: String, pub message: String }           // Display "path: message"
pub enum FormatError {
    WrongFormat { expected: &'static str },
    UnsupportedVersion { format: &'static str, version: u32 },
    Parse { path: String, line: Option<usize>, message: String },
    Invalid(Vec<Problem>),                                             // Display lists every problem
    Io(std::io::Error),
    Incomplete { steps: u32 },                                         // an episode without its end
}
// envelope.rs
pub trait Format { const NAME: &'static str; const VERSION: u32; }
pub struct FormatName<F>(PhantomData<fn() -> F>);     // serialises NAME, accepts only NAME
pub struct FormatVersion<F>(PhantomData<fn() -> F>);  // serialises VERSION, accepts only VERSION
// text.rs, pub(crate)
fn load_ron<T: Format + DeserializeOwned>(text: &str) -> Result<T, FormatError>;
fn load_json<T: Format + DeserializeOwned>(text: &str) -> Result<T, FormatError>;
fn save_ron<T: Serialize>(value: &T) -> Result<String, FormatError>;          // pretty, implicit_some
fn save_json<T: Serialize>(value: &T, style: JsonStyle) -> Result<String, FormatError>; // Pretty | Compact
// checks.rs, pub(crate)
struct Checks { … }  // collects problems; `finish(self) -> Result<(), FormatError>`
// methods take `path: impl Display`: require(ok, path, message), finite(path, &[f32]),
// positive, not_negative, unit_quaternion(path, &[f32; 4]) (length within 1e-3 of 1), unit_vector,
// not_empty(path, &str), names(list_path, key, names iterator) (non-empty and unique),
// relative_path(path, &str), commit(path, &str) (40 lower-case hex), sha256 (64),
// nested(prefix, Result<(), FormatError>) (adds a nested value's problems with their paths prefixed)
```

Each format struct starts with `pub format: FormatName<Self>, pub version: FormatVersion<Self>`; both
types implement `Clone, Copy, Debug, Default, PartialEq` without a bound on `F`. `relative_path` rejects empty, absolute (also
`C:`), `..` as a component, and `\`.

- [ ] **Step 1:** Write failing unit tests, against a small format `Sample` in the test module (one
  `f32`, one optional vector, one enum with a struct variant, `deny_unknown_fields`):
  - RON and JSON: value → save → load gives an equal value; the optional key is absent when unset and
    has no `Some` in RON; the vector is `(x, y, z)` in RON.
  - `format` and `version` last in the file load too; both RON `(…)` and `Sample(…)` load.
  - version 2 with an unknown key → `UnsupportedVersion { version: 2 }`; another format's name →
    `WrongFormat`; a missing `format` or `version`, an empty text, `version: -1` → `Parse`.
  - unknown key at the top, and inside the enum variant → `Parse` whose path ends in that key, with
    its line; missing key → path of the parent, message contains the key; a key given twice, text
    after the value → `Parse`.
  - BOM and CRLF load, RON and JSON; an integer where a float is expected loads.
  - each method of `Checks`: one good, one bad, NaN and infinity where floats are taken; two broken
    rules give two problems; `nested("header.body", …)` gives `header.body.parts[0].mass`.
- [ ] **Step 2:** Run `cargo nextest run -p motion-formats`; expect compile failure, then failures.
- [ ] **Step 3:** Implement. The envelope is a type that ignores other keys and is read through
  `deserialize_struct` with the format type's name, so `Sample(…)` is accepted. Errors come from
  `serde_path_to_error`; the line from `ron`'s span (`Deserializer::span_error`) or
  `serde_json::Error::line`; `end()` is called after the value.
- [ ] **Step 4:** Tests pass; run the checks of "Rules for every task" and `cargo deny --locked check`.
- [ ] **Step 5:** Commit `feat(contracts): add the formats crate and its shared rules`.

### Task 2: Body, joint angles

**Files:**
- Create: `src/{body,angles}.rs`, `docs/contracts/body.md`, `docs/contracts/examples/doll.body.ron`,
  `tests/formats/{main,support,body,examples,pages}.rs`, `tests/rapier_angles.rs`
- Modify: `Cargo.toml` of workspace (`rapier3d = "=0.36.1"`) and crate (dev-dependency)

**Interfaces — produces:**

```rust
pub struct Body { format, version, name: String, parts: Vec<Part>,
                  no_contact: Option<Vec<(String, String)>>, joints: Vec<Joint> }
pub struct Part { name, shape: Shape, mass: f32, position: [f32; 3], friction: f32, roles: Option<Vec<Role>> }
pub enum Shape { Capsule { axis: Axis, half_length: f32, radius: f32 }, Box { half_extents: [f32; 3] }, Ball { radius: f32 } }
pub enum Axis { X, Y, Z }                     // fn index(self) -> usize
pub enum Role { Pelvis, Chest, Head, Foot, Striker }
pub struct Joint { name, parent: String, child: String, anchor: [f32; 3], frame: Option<[f32; 4]>, axes: Vec<JointAxis> }
pub struct JointAxis { axis: Axis, limits: Limits, motor: Motor }
pub struct Limits { min: f32, max: f32 }   pub struct Motor { stiffness: f32, damping: f32, max_torque: f32 }
pub fn load(&str) -> Result<Body, FormatError>;  pub fn save(&Body) -> Result<String, FormatError>;
pub fn validate(&Body) -> Result<(), FormatError>;
impl Body { pub fn part_index(&self, name: &str) -> Option<usize>; pub fn pelvis(&self) -> Option<usize>;
            pub fn axis_count(&self) -> usize; pub fn parent_joint(&self, part: &str) -> Option<&Joint>; }
// angles.rs
pub fn joint_angles(rotation: [f32; 4], joint: &Joint) -> Vec<f32>;            // one per axis, file order
pub fn rotation_from_angles(angles: &[f32], joint: &Joint) -> [f32; 4];        // missing angles count as 0
```

Test support: `support::example(name) -> String` and `support::paths(Result<(), FormatError>) ->
Vec<String>` (the problems' paths). Later tasks add one module each to `tests/formats/main.rs`, one
row to the list of examples in `examples.rs` and one to the list of pages in `pages.rs`.

- [ ] **Step 1:** Write the example: a synthetic doll (say so in a comment), 5 parts — `pelvis`
  (Box, role Pelvis), `chest` (Capsule, Chest), `head` (Ball, Head), `arm` (Capsule), `hand` (Ball,
  Striker) — 4 joints, one with `frame`, one with three axes, one with one; `no_contact` used once;
  lowest point on `y = 0`.
- [ ] **Step 2:** Write failing tests in `body.rs` (`// AC: MP-01.1, MP-01.8`), each changing the
  example and comparing the path: unknown key at the top, in a part and in a shape; joint naming a
  missing parent, a missing child; mass 0, negative, NaN, infinite; limit `3.1415927` accepted, the
  next larger `f32` rejected (`joints[0].axes[0].limits.max`), the same for `min`; `min == max`;
  every size 0; negative friction, stiffness, damping, torque; joint without axes; axis twice; joint
  from a part to itself; a part with two parent joints; `no_contact` with a missing part, with the
  same part twice, and the same pair listed twice in either order; a cycle; two trees; no pelvis;
  two pelvises; pelvis not the root; duplicate part and joint name; empty name; `frame` of length 0;
  several broken rules reported at once; save and load give the same value. `examples.rs`
  (`MP-01.8`): every example loads and `load(save(x)) == x`.
- [ ] **Step 3:** Write failing tests of the angles in `angles.rs`: one axis, r = turn of 0.7 about X
  → 0.7; ±π/2, and π (sign free); two axes, known q → `2·asin(q_i)`; a frame that turns X to Y: a
  world turn about Y gives the angle on axis X; `-r` gives the same as `r`; a twist on a locked axis is dropped and the
  rest scaled; nothing left → zeros; three angles of 2.5 each → a unit quaternion, no NaN; round trip
  angles → rotation → angles within 1e-4 for reachable angles.
- [ ] **Step 4:** Write `tests/rapier_angles.rs`: a parent held fixed at a turned pose, a child,
  locked translations, both local frames turned by `frame`, `ForceBased` motors, no gravity. (a) for
  several two- and three-axis targets below 1 rad, run until rest: `joint_angles` of
  the final relative rotation equals the targets within 0.01, and equals Rapier's pose from
  `rotation_from_angles` within 0.01; (b) stiffness 0, target velocities only: after settling, the child's angular
  velocity relative to the parent, expressed in the joint frame of the parent, equals the targets
  within 1 %.
- [ ] **Step 5:** Run and see them fail; implement; `validate` checks the tree by walking from the
  root and never recurses without a bound.
- [ ] **Step 6:** Write `docs/contracts/body.md`: purpose, file name, link to the example, tables with
  the header `| Key | Content |` (one key per row, first cell the bare key in backticks, `?` for
  optional), units, rules, rejections, all from §5 and §6.1, including that limits and motors measure
  angles differently and that motors work well only below a total turn of 180°. `pages.rs`
  (`MP-01.8`): the set of keys in the example (serialised to `serde_json::Value`, every object key at
  any depth, without the contents of `conditions`; enum variant names are listed on the page in a
  table with the header `| Variant | Content |` and excluded or compared as variants) equals the set
  of keys in the page's `Key` tables; the page links its example.
- [ ] **Step 7:** Checks pass (`cargo deny` too, for rapier); commit `feat(contracts): add the body format and joint angles`.

### Task 3: Clip

**Files:** Create `src/clip.rs`, `docs/contracts/clip.md`, `docs/contracts/examples/step.clip.json`,
`tests/formats/clip.rs`.

**Interfaces — consumes:** Task 1, `Body`. **Produces:**

```rust
pub struct Clip { format, version, name, source: Source, rate: f32, body: Option<String>, cyclic: bool,
                  skeleton: Vec<Bone>, root: RootTrack, joints: Vec<JointTrack> }
pub struct Source { title, url, licence: String, file: Option<String> }
pub struct Bone { name, parent: Option<String>, offset: [f32; 3] }
pub struct RootTrack { positions: Vec<[f32; 3]>, rotations: Vec<[f32; 4]> }
pub struct JointTrack { joint: String, rotations: Vec<[f32; 4]> }
pub fn load/save/validate;  pub fn check_with_body(&Clip, &Body) -> Result<(), FormatError>;
impl Clip { pub fn frames(&self) -> usize; pub fn duration(&self) -> f32; }
```

`save` writes compact JSON. Two rotations are "the same within 1e-3" when the vector part of
`inverse(a)·b`, both scaled to length 1, is at most 1e-3 long. The closing frame's tilt is right when
the x and z parts of `last · inverse(first)` are at most 1e-3 long together.

- [ ] **Step 1:** Example: a synthetic cyclic clip for `doll` (title says synthetic, licence
  `CC0-1.0`, `url` of this repository, `file` set), 4 frames, retargeted, its cycle moves 0.5 m
  forward and turns by 0.2 rad about Y.
- [ ] **Step 2:** Failing tests (`MP-01.2, MP-01.8`): unknown key; track for a joint not in the
  skeleton, for the root, twice; two roots; no root; a bone listed before its parent; unknown parent;
  a track shorter than the root's, positions and rotations of different length; 1 frame; a rotation
  of length 0 and 1.01; empty title, url, licence; rate 0, negative; closing frame off by 0.01 rad in
  one joint, by 2 mm in height, by a tilt of 0.01 rad; closing rotation written as `-q` accepted;
  closing frame turned and moved on accepted; the same faults accepted when `cyclic` is false; NaN;
  source file `../x`. With the body: `body` missing or another name; a bone that is no part; a part
  missing from the skeleton; root not the pelvis; wrong parent; offset off by 2 mm rejected, by
  0.5 mm accepted.
- [ ] **Step 3:** Fail, implement, pass. **Step 4:** Page. **Step 5:** Commit `feat(contracts): add the clip format`.

### Task 4: Scene and bumpy ground

**Files:** Create `src/{scene,ground}.rs`, `docs/contracts/scene.md`,
`docs/contracts/examples/bumps.scene.ron`, `tests/formats/scene.rs`.

**Interfaces — consumes:** Task 1, `Body`. **Produces:**

```rust
pub struct Scene { format, version, name, body: String, ground: Ground, start: Start, clips: Option<Vec<SceneClip>>,
                   shoves: Option<Vec<Shove>>, helper: Option<HelperSettings>, seed: u64, steps: u32 }
pub enum Ground { Flat { friction: f32 }, Bumpy { friction: f32, height: f32, cell: f32, size: f32, seed: u64 } }
pub struct Start { position: [f32; 2], yaw: f32, pose: Pose }   pub enum Pose { Rest, Clip }
pub struct SceneClip { file: String, start_step: u32, from: Option<f32> }
pub struct Shove { part: String, start_step: u32, steps: u32, force: [f32; 3] }
pub struct HelperSettings { hip_height, stiffness, damping, upright_stiffness, upright_damping,
                            max_up_force, max_side_force, max_upright_torque: f32 }
pub fn load/save/validate;  pub fn check_with_body(&Scene, &Body) -> Result<(), FormatError>;
// ground.rs
pub struct HeightGrid { pub cells: usize, pub cell: f32, pub heights: Vec<f32> }  // (cells + 1)² points
impl HeightGrid { pub fn at(&self, x: usize, z: usize) -> Option<f32>; }
pub fn heights(ground: &Ground) -> Result<Option<HeightGrid>, FormatError>;       // None when flat
```

Point order: z from `-size/2` upwards in the outer loop, x likewise in the inner one. Point `k` takes
the `k`-th output `u` of SplitMix64 started at `seed` (state += 0x9E3779B97F4A7C15, then the mixing
constants 0xBF58476D1CE4E5B9, 0x94D049BB133111EB with shifts 30, 27, 31); its height is
`(2·(u >> 11)·2⁻⁵³ − 1)·height`, computed in f64. A size is a whole number of cells when `size/cell`
(f64) is within 1e-3 of an integer from 1 to 4096.

- [ ] **Step 1:** Example: body `docs/contracts/examples/doll.body.ron`, `Bumpy`, pose `Clip`, two
  clips, one shove on `chest`, a helper, 600 steps.
- [ ] **Step 2:** Failing tests (`MP-01.6, MP-01.8`): every rejection of §6.6 with its path — steps 0;
  shove or clip starting at `steps`; shove of 0 steps; first clip not at 0; clips out of order; pose
  `Clip` without clips and with an empty list; for `body` and for a clip's `file`: `/a`, `C:/a`,
  `a/../b`, `a\b`, empty; negative friction, height, each helper value; cell 0, size 0, size not a
  whole number of cells, 4097 cells; negative `from`; NaN and `inf` written in the RON text; unknown
  key inside `Bumpy(…)`; shove on a missing part. Ground (unit tests): SplitMix64 with seed 0 starts
  with 0xE220A8397B1DCDAF, 0x6E789E6AA1B965F4, 0x06C45D188009454F; the first four heights of a fixed
  grid as literals; count `(cells+1)²`; all within ±height; the same seed gives the same grid,
  another seed another; `size: 0.3, cell: 0.1` gives 3 cells; `Flat` gives `None`; an invalid ground
  gives an error and allocates nothing.
- [ ] **Step 3:** Fail, implement, pass. **Step 4:** Page, with start, placement, point order and
  generator. **Step 5:** Commit `feat(contracts): add the scene format and the bumpy ground`.

### Task 5: Physics settings, conditions, results

**Files:** Create `src/{physics,conditions,results}.rs`, `docs/contracts/results.md` (with the physics
settings), `docs/contracts/examples/sweep.results.json`, `tests/formats/{physics,results}.rs`.

**Interfaces — produces:**

```rust
pub struct PhysicsSettings { rapier_version: String, features: Vec<String>, steps_per_second: u32, gravity: [f32; 3],
    joints: JointKind, solver_iterations: u32, internal_pgs_iterations: u32, stabilization_iterations: u32,
    warmstart_joints: bool, max_ccd_substeps: u32 }     pub enum JointKind { Impulse, Multibody }
impl PhysicsSettings { pub fn validate(&self) -> Result<(), FormatError>; pub fn dt(&self) -> f32;
    pub fn differences(&self, other: &Self) -> Vec<&'static str>;  // the keys that differ, file order
    pub fn to_json(&self) -> Result<String, FormatError>; pub fn from_json(&str) -> Result<Self, FormatError>; }
pub enum ConditionValue { Text(String), Number(f64) }              // a bare string or number in the file
pub struct Conditions(BTreeMap<String, ConditionValue>);           // rejects a name given twice
impl Conditions { pub fn new(BTreeMap<…>) -> Self; pub fn get(&self, &str) -> Option<&ConditionValue>; pub fn iter(&self) }
pub struct Results { format, version, question: Option<Question>, command: String, commit: String, dirty: bool,
    machine: Machine, physics: Physics, seeds: Vec<u64>, values: Vec<Measure> }
pub enum Question { R1, R2, R3, R4 }   pub struct Machine { os, arch, cpu: String, cores: u32 }
pub enum Physics { Rapier(PhysicsSettings), NotUsed { reason: String } }   // `rapier`, `not_used`
pub struct Measure { name: String, value: f64, unit: String, conditions: Option<Conditions> }
pub fn results::load/save/validate;
```

`differences` destructures both values, so a new field does not
compile until it is compared.

- [ ] **Step 1:** Example: a synthetic sweep (the command says so) for `R1`, two values with the same name and other conditions,
  one text and one number condition.
- [ ] **Step 2:** Failing tests (`MP-01.7, MP-01.8`): commit with 39 digits, upper case; empty
  command, os, arch, cpu, unit, `values`; 0 cores; same name and conditions twice, also with the
  conditions in another order; the same name without conditions twice; `not_used` with an empty
  reason; `not_used` with a question; `not_used` without a question accepted; `physics` missing;
  unknown key in `physics.rapier`; a condition given twice, empty name, `true` as a value; a value `1e999`; 0 steps per
  second; 0 solver iterations; empty Rapier version; features unsorted, twice; NaN gravity in code;
  `differences` names exactly the changed keys, one test per key; `to_json`/`from_json` round trip,
  unknown key refused.
- [ ] **Step 3:** Fail, implement, pass. **Step 4:** Page. It says that a new version of results keeps
  the old type readable. **Step 5:** Commit `feat(contracts): add the results format and physics settings`.

### Task 6: Observation and action layout

**Files:** Create `src/layout.rs`, `docs/contracts/layout.md`,
`docs/contracts/examples/reach.layout.json`, `tests/formats/layout.rs`.

**Interfaces — produces:**

```rust
pub struct Layout { format, version, name: String, layout_version: u32, observations: Vec<Observation>, actions: Vec<Action> }
pub struct Observation { name, size: u32, unit: Unit, components: Vec<String>, description: String }
pub struct Action { name, size: u32, unit: Unit, components: Vec<String>, low: Vec<f32>, high: Vec<f32>, description: String }
pub enum Unit { … }   // written `m`, `rad`, `m/s`, `rad/s`, `N`, `N·m`, `kg`, `s`, `1`
pub fn load/save/validate;                                       // save: pretty JSON
impl Layout { pub fn file_name(&self) -> String;                 // `<name>.v<layout_version>.json`
    pub fn observation_offsets(&self) -> Vec<usize>; pub fn action_offsets(&self) -> Vec<usize>;
    pub fn observation_size(&self) -> usize; pub fn action_size(&self) -> usize; }
pub enum ExportError { Missing { path: PathBuf }, Differs { path: PathBuf }, Format { path: PathBuf, source: FormatError },
                       Io { path: PathBuf, source: std::io::Error } }
pub fn check_exported(layout: &Layout, folder: &Path) -> Result<(), ExportError>;
pub fn export(layout: &Layout, folder: &Path) -> Result<PathBuf, ExportError>;  // same content: Ok, nothing written
```

The message of `Differs` says to raise `layout_version` and export again. `export` creates the folder
and opens the new file with `create_new`.

- [ ] **Step 1:** Example layout with two observations, one action, a synthetic description.
- [ ] **Step 2:** Failing tests (`MP-01.3, MP-01.8`): every rejection of §6.3; `low` or `high` of the
  wrong length; the names `../x`, `A`, empty; every unit is read and written as in the spec, `deg` is
  refused; offsets of sizes 3, 1, 2 are 0, 3, 4. Exports in a temporary folder: exported →
  `check_exported` passes; a changed term name, size, unit, order, bound, description → `Differs`,
  and `export` → `Differs` with the file unchanged; the same change with `layout_version` 2 →
  `check_exported` is `Missing`, `export` works, both files exist, both pass; exporting twice is `Ok`;
  a broken file in the folder → `Format`.
- [ ] **Step 3:** Fail, implement, pass. **Step 4:** Page, with the rule for `layouts/`. **Step 5:**
  Commit `feat(contracts): add the layout format and its export`.

### Task 7: Episode

**Files:** Create `src/episode/{mod,records,writer,reader}.rs`, `docs/contracts/episode.md`,
`docs/contracts/examples/fall.episode.msgpack`, `tests/formats/{episode,episode_damage}.rs`.

**Interfaces — consumes:** `Body`, `Scene` (and `scene::check_with_body`), `PhysicsSettings`,
`Conditions`. **Produces:**

```rust
pub struct Header { format, version, body: Body, scene: Scene, clips: Vec<ClipHash>, controller: String,
    conditions: Option<Conditions>, physics: PhysicsSettings, commit: String, rewards: Vec<String>, start: Vec<PartState> }
pub struct ClipHash { sha256: String }
pub struct PartState { position: [f32; 3], rotation: [f32; 4], velocity: [f32; 3], angular_velocity: [f32; 3] }
pub struct Step { step: u32, parts: Vec<PartState>, targets: Vec<Target>, helper: HelperWrench, contacts: Vec<Contact>, rewards: Vec<f32> }
pub struct Target { angle: f32, velocity: f32 }   pub struct HelperWrench { force: [f32; 3], torque: [f32; 3] }
pub struct Contact { part: u32, other: ContactOther, point: [f32; 3], normal: [f32; 3], impulse: f32 }
pub enum ContactOther { Ground, Part(u32) }
pub struct End { steps: u32, reason: EndReason }   pub enum EndReason { Finished, Fell, Stopped }
impl Header { pub fn validate(&self) -> Result<(), FormatError>; }
impl<W: Write> EpisodeWriter<W> { pub fn new(write: W, header: &Header) -> Result<Self, FormatError>;
    pub fn step(&mut self, step: &Step) -> Result<(), FormatError>; pub fn finish(self, reason: EndReason) -> Result<W, FormatError>; }
impl<R: Read> EpisodeReader<R> { pub fn new(read: R) -> Result<Self, FormatError>; pub fn header(&self) -> &Header;
    pub fn end(&self) -> Option<End>; }                       // Some only once the whole stream was read and is right
impl<R: Read> Iterator for EpisodeReader<R> { type Item = Result<Step, FormatError>; }  // ends after the first error
```

The first record is read through a `Read` that keeps the bytes, once as envelope and then, from those
bytes, as header. An `UnexpectedEof` anywhere is `Incomplete { steps }` with the number of whole steps
returned; other I/O errors are `Io`. After `end` the reader asks for one more byte, and one there is an error.
The writer checks each step like the reader and flushes in `finish`. NaN is allowed in steps and in
`start`, nowhere else in the header.

- [ ] **Step 1:** Failing tests (`MP-01.4, MP-01.8`) with an episode built in code (`support`): body
  and scene are those of the examples, 3 steps, a contact with the ground and one between two parts,
  two rewards, conditions `control_delay_steps`. Round trip compares every float by `to_bits`, with NaN (also with a payload),
  ±infinity, -0.0 and a subnormal in the steps and in `start`; the conditions and the end come back;
  the committed example equals the bytes this value writes (an `#[ignore = "run by hand to write the
  example again"]` test writes it). Rejections: no header first; empty input; version 2; a JSON text;
  an invalid body, scene, a shove on a missing part; hash of 63 digits, upper case; one hash too few;
  empty controller; bad commit; `start`, `parts`, `targets`, `rewards` of the wrong length, by reader
  and writer; contact with a part that does not exist, as `part` and as `other`; steps 0, 2; first
  step 1; `end` with a wrong count; a byte after `end`; two episodes in a row; a second header; an unknown key in a
  step.
- [ ] **Step 2:** Failing tests of damage: for every length `n` below the whole, reading the first `n`
  bytes never panics, returns exactly the whole steps, then `Incomplete`, and `end()` is `None`; every
  single byte of the example set to 0xFF, 0x00 and 0xDD never panics; a length prefix of 4 GiB in
  place of an array and of a string gives an error (the reader's stream has 16 bytes left).
- [ ] **Step 3:** Fail, implement, pass; write the example. **Step 4:** Page: records, order, what a
  step stands for, cut files. **Step 5:** Commit `feat(contracts): add the episode format`.

### Task 8: Strike reports

**Files:** Create `src/strike.rs`, `docs/contracts/strikes.md`,
`docs/contracts/examples/punch.strikes.json`, `tests/formats/strike.rs`.

**Interfaces — produces:**

```rust
pub struct Strikes { format, version, episode: String, detection: Detection, attempts: Option<Vec<Attempt>>, strikes: Vec<Strike> }
pub struct Detection { min_speed: f32, min_gap: u32, window: u32 }
pub struct Attempt { part: String, first_step: u32, last_step: u32 }
pub struct Strike { attempt: Option<u32>, part: String, step: u32, velocity: [f32; 3], relative_velocity: [f32; 3],
                    momentum_change: [f32; 3], direction: [f32; 3], helper_share: f32 }
pub fn load/save/validate;
```

- [ ] **Step 1:** Example with three attempts and two strikes, so one attempt missed.
- [ ] **Step 2:** Failing tests (`MP-01.5, MP-01.8`). Always: direction of length 0 and 1.01; negative
  helper share; `relative_velocity · direction` 0 and negative; negative `min_speed`; `window` 0;
  strike before step `window`; empty episode name. Without attempts: strikes out of step order;
  closer than `min_gap` on one part (exactly `min_gap` accepted; another part accepted); slower than
  `min_speed` (a speed within 1e-4 m/s of it accepted); a strike with an `attempt`. With attempts: no index; an index out of range; outside its
  steps; another part; two for one attempt; `last_step` before `first_step`; slower than `min_speed`
  accepted; an attempt without a strike accepted.
- [ ] **Step 3:** Fail, implement, pass. **Step 4:** Page: the whole definition of §6.5, since P07
  builds from it. **Step 5:** Commit `feat(contracts): add the strike report format`.

### Task 9: The check `results` and the gate

**Files:**
- Create: `xtask/src/checks/results.rs`, `xtask/tests/results.rs`, `docs/contracts/README.md`
- Modify: `xtask/Cargo.toml` (`motion-formats.workspace = true`), `xtask/src/{verdict,scope,gate,tools,main}.rs`,
  `xtask/src/checks/mod.rs`, `xtask/README.md`, `xtask/tests/gate_doc.rs`,
  `xtask/tests/workflows/{ci,caches}.rs`, tests in `scope.rs`, `code_paths.rs`,
  `checks/approval/protected.rs`, `gate.rs`; `docs/gate.md`, `gate/code-paths.toml`,
  `gate/protected-paths.toml`, `.github/actions/{setup,xtask}/action.yml`; delete
  `docs/contracts/.gitkeep` and `crates/.gitkeep`

**Interfaces — consumes:** `motion_formats::results::load`, `FormatError`. **Produces:**
`Check::Results` (name `results`, in `GATE_ORDER` after `DataLicences`),
`checks::results::run(root: &Path) -> Result<Verdict>`, the subcommand `results` with the visible
alias `results-check`.

- [ ] **Step 1:** Failing tests in `xtask/tests/results.rs` (`MP-01.7`) on temporary git repositories,
  through library and binary: a valid file, `answer.md`, `.gitkeep`, an empty and a missing folder
  pass; a broken file, also in a subfolder and also untracked, fails and names the file and the path
  of the key; a missing key is named; `notes.txt`, `x.JSON` and `sub/answer.md` fail; a file git ignores passes; a tracked file deleted on
  disk passes; a file that is not UTF-8 and a symbolic link (Unix) fail; a file whose keys and values
  contain `::error::boom` gives a finding without `boom` or `::`; `results-check` is the same command; a docs-only
  branch with a broken results file fails `gate` (through `gate`'s run, `scope`); all four files that
  leave out `results` today (`gate_doc.rs`, `workflows/ci.rs`) no longer do.
- [ ] **Step 2:** Failing gate tests: `runs_for_docs` and `runs_for_gate_docs` include `Results`;
  `docs/contracts/body.md` and `docs/contracts/examples/x.json` are code; `crates/motion-formats/src/body.rs` is protected
  and `crates/other/src/lib.rs` is not; `caches.rs`: for every path dependency of xtask that
  `cargo metadata` reports inside the workspace, `<its folder>/**` is in the cache key; the list of globs in
  `docs/gate.md` §5 names every pattern of `gate/protected-paths.toml` if a test of that kind exists.
- [ ] **Step 3:** Implement. Files: `git.tracked_files()` and `git.untracked()` under `docs/results/`.
  A finding for `Invalid` has one line per problem, path and message (ours); one for `Parse` has path and line,
  and serde's text only when it starts with ``missing field ` ``; characters of a path other than
  letters, digits, `_`, `.`, `[`, `]`, `-` become `?`. `not_needed` texts in `scope.rs` name the check.
- [ ] **Step 4:** `gate/code-paths.toml`: `"docs/contracts/**"` in `always_code`.
  `gate/protected-paths.toml`: `"crates/motion-formats/**"`. Both cache keys: add
  `'crates/motion-formats/**'` after `'xtask/**'`. `docs/gate.md` §1: `results` in the two rows of
  "When a check is not needed", a sentence that `docs/contracts/**` counts as code, the row of
  `results` without "(from P01 on)"; §5: the crate.
- [ ] **Step 5:** `docs/contracts/README.md`: the seven formats with page, example and module; the
  conventions of §5.1 to §5.3; how a contract changes (§9).
- [ ] **Step 6:** Checks pass, `cargo xtask gate` passes. Commit in two parts:
  `feat(gate): add the results check` and `docs(contracts): list the formats and their rules`.
