# P04 Recorder and Viewer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a recorder interface, a recorder that writes the episode file, one that shows an episode in
rerun, and `motion replay` for one or two episodes.

**Architecture:** `motion-record` holds the trait and the file recorder and knows only
`motion-formats`. `motion-viewer` turns header and steps into plain pictures (tested with numbers)
and translates those to rerun; it also writes the `.rrd` of a replay and knows how to start the
viewer. `motion-cli` has a thin command over it.

**Tech Stack:** Rust 1.99.1, `rerun` =0.47.0 (feature `sdk` only), `thiserror`, `tracing`, `clap`,
`tempfile`, `sysinfo` 0.40; `rapier3d` and `re_log_encoding` as dev-dependencies only.

**Spec:** `docs/specs/phases/P04-recorder-and-viewer.md` (called "the spec" below; §n means its
section n).

## Files and areas this phase touches

- New: `crates/motion-record/**`, `crates/motion-viewer/**`, `crates/motion-cli/src/commands/replay.rs`,
  `crates/motion-cli/tests/replay.rs`
- New, in the pull request of Task 1: `crates/motion-cli/**`, `crates/motion-provenance/**`
- Changed: `Cargo.toml` (`[workspace.dependencies]` only), `Cargo.lock`, `docs/status.md`
- Protected paths: none.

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

**MP-04 Recorder and viewer**
- MP-04.1 A recorder interface takes episode steps; the simulation and the trainer depend only on
  the interface, never on a viewer.
- MP-04.2 A file recorder writes the episode record of P01; a rerun recorder shows bodies, contacts,
  helper force as an arrow and motor targets as a ghost pose.
- MP-04.3 `motion replay <episode>` opens a recorded episode in rerun.
- MP-04.4 Two episodes can be shown side by side, for the comparisons of P11.

**Rules for every task**

- Tests first. A test that proves an AC has `// AC: MP-04.n` directly above `#[test]`.
- Library code: no `unwrap`, `expect`, `panic`, `print`, `allow`, no indexing that can panic on data
  from outside; every public item documented; clippy pedantic is an error. Files below 400 lines.
- Errors with `thiserror`; `anyhow` only in `motion-cli`; logging with `tracing`.
- Every crate has a `README.md` of a few lines, inherits the workspace lints
  (`[lints] workspace = true`) and the workspace package keys, as `crates/motion-formats` does. Every
  third-party version is in `[workspace.dependencies]`.
- Tests find files from `env!("CARGO_MANIFEST_DIR")`, need no network, open no viewer, and make no
  assumption about one OS. Fixtures are synthetic and say so. The example episode is
  `docs/contracts/examples/fall.episode.msgpack`.
- Never touch a protected path (`gate/protected-paths.toml`), `crates/motion-formats` included.
- Commits: `feat(viewer): …` (scope `cli` for `motion-cli` and `motion-provenance`), at most 72
  characters, footers `Refs: MP-04.n`, `Phase: P04`, `Co-Authored-By: Claude Code <noreply@anthropic.com>`.
- Before each commit: `cargo fmt --all`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo nextest run -p <crate> --locked`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`, `cargo xtask lints`; and
  `cargo deny --locked check` when `Cargo.lock` changed. Subagents never push.

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. **Shapes are logged as temporal data, not static** (§6.2 says static). A probe on 24 Dec 2026
   showed that `Clear` on an entity with a static shape removes only its transform: the shape jumps
   to the origin instead of disappearing. So the shape is logged when a part appears, at the start or
   after a gap, and `Clear::flat` hides it.
2. **Rows are written with `RecordingStream::record_row(path, PendingRow, false)`** and an explicit
   `TimePoint`. `log` and `set_time_*` keep the time per thread, and §5 promises that no recorder
   uses anything thread-local. This also leaves out rerun's timelines `log_time` and `log_tick`.
3. The stream is built with `.enabled(true)`: otherwise the environment variable `RERUN=off` makes
   rerun drop everything without an error.
4. `--save` takes only a path that ends in `.rrd`, so a slip cannot overwrite an episode, and
   replaces an existing `.rrd`, which can be made again. The recording is written to a temporary file
   in the same folder and renamed when complete, so an error leaves neither half a file nor a damaged
   old one.
5. The reading of episodes, the writing of the `.rrd` and the command line of the viewer are in
   `motion-viewer`; `commands/replay.rs` only parses, warns, starts the viewer and waits
   (decision 0007: the work is in the library crate).
6. A rotation of length 0 is not drawable and counts as not finite. Others are scaled to length 1.
7. One text log entry per part and per kind of thing (body, ghost, helper, contacts, plot), at the
   first bad step only, so a flickering part does not flood the log.
8. The plot shows `max(0, force.y) / weight`, the definition of P07 (its spec §5.4). Without gravity
   there is no share and no plot.
9. The flat ground is drawn up to 10 km from the origin, so a body thrown to 1e38 m asks for no tile.
10. An episode cut off is closed with `RerunRecorder::finish_cut_off`, which logs that the recording is
    incomplete: no end reason would be true.

## Review Focus

- A failed simulation: a part that becomes NaN and later finite again disappears and comes back, and
  does not jump to the origin (Task 5, seen in Task 8).
- `motion replay a.episode.msgpack --save a.episode.msgpack`: refused, the episode is untouched
  (Task 7).
- `RERUN=off` in the environment: the `.rrd` is written all the same (Task 6).
- An episode whose part names hold `/`, spaces or umlauts, such as `arm/left`: one entity per part
  (Task 5).
- The disk is full only when the last bytes are flushed: `finish` returns the error (Task 2 for the
  file, Task 6 for the `.rrd`).

## Order

Task 1 is a pull request of its own from the branch `fix/motion-cli-skeleton` (on a `phase/` branch
`ac-trace` would ask for every AC of P04), built in the same worktree before the rest. Tasks 2 to 8 are on
`phase/P04-recorder-viewer`. Task 4 needs P03's `part_poses`, Task 7 needs Task 1; when one is not on
`main` yet, its branch is merged into the phase branch, and never written a second time.

---

### Task 1: The `motion` command and the provenance of results (own pull request)

**Files:**
- Create: `crates/motion-provenance/{Cargo.toml,README.md,src/lib.rs,src/error.rs,src/git.rs,src/machine.rs,tests/provenance.rs}`
- Create: `crates/motion-cli/{Cargo.toml,README.md,src/main.rs,src/commands.rs,tests/cli.rs}`
- Modify: `Cargo.toml` (`sysinfo = { version = "0.40", default-features = false, features = ["system"] }`,
  `motion-provenance = { path = "crates/motion-provenance" }`), `Cargo.lock`

**Interfaces — produces:**

```rust
// motion-provenance
pub struct Provenance { pub command: String, pub commit: String, pub dirty: bool,
                        pub machine: motion_formats::results::Machine }
pub struct Commit { pub hash: String, pub dirty: bool }
pub fn collect(args: impl IntoIterator<Item = impl AsRef<str>>, repo: &Path) -> Result<Provenance, ProvenanceError>;
pub fn of_process() -> Result<Provenance, ProvenanceError>;   // std::env::args_os (lossy) and the current folder
pub fn command_line(args: impl IntoIterator<Item = impl AsRef<str>>) -> String;
pub fn commit(repo: &Path) -> Result<Commit, ProvenanceError>;
pub fn machine() -> Result<Machine, ProvenanceError>;
pub enum ProvenanceError { NoGit(io::Error), NotARepository { folder: PathBuf }, Git { message: String },
                           CurrentFolder(io::Error), Cores(io::Error) }
// motion-cli, src/commands.rs: `#[derive(clap::Subcommand)] pub enum Command {}` with
// `pub fn run(self) -> anyhow::Result<()>`; a command is `src/commands/<name>.rs` with its `Args`
// struct and `pub fn run(args: Args) -> anyhow::Result<()>`, one enum line and one match arm.
```

- `command_line` joins with spaces; an argument that is empty or holds white space or `"` is put in
  double quotes with `\"` for a quote. The first argument is reduced to its file name without `.exe`,
  so results of two machines read alike and hold no home folder.
- `commit` runs `git -C <repo> rev-parse --verify HEAD` and
  `git -C <repo> status --porcelain --untracked-files=no`, with `GIT_DIR`, `GIT_WORK_TREE` and
  `GIT_INDEX_FILE` removed from the environment (a git hook sets them) and `LC_ALL=C`. `dirty` is
  whether `status` prints anything.
- `machine`: `std::env::consts::{OS, ARCH}`, the brand of the first CPU of `sysinfo`, trimmed, or
  `unknown` when it is empty, and the number of physical cores, or of
  `std::thread::available_parallelism` when `sysinfo` knows none.
- `main` returns `ExitCode`; it sets up `tracing_subscriber` on stderr with `RUST_LOG`, default
  `info`, parses with `clap` (name `motion`, `--version`), runs, and prints an error as
  `error: {error:#}` on stderr with exit code 1.

- [ ] **Step 1: failing tests of `motion-provenance`**: `command_line(["/x/motion.exe", "bench", "a b"])`
  is `motion bench "a b"`; `["motion", ""]` is `motion ""`; in a temporary repository made with `git`
  (own `user.name`, `user.email` and `commit.gpgsign=false` through `-c`) the hash is 40 hex digits and
  `dirty` false, true after a tracked file changed, false with only an untracked file; a folder that is
  no repository gives `NotARepository`, a repository without a commit `Git`; a private function that
  takes the program name gives `NoGit` for a program that does not exist; `machine()` has no empty text
  and at least 1 core; a `Results` built from `collect` passes `results::validate`.
- [ ] **Step 2: run them** (`cargo nextest run -p motion-provenance`), they fail to compile.
- [ ] **Step 3: implement**, run again, all pass.
- [ ] **Step 4: failing tests of `motion-cli`** with `env!("CARGO_BIN_EXE_motion")`: `--help` exits 0
  and names `motion`; `--version` exits 0; no argument and an unknown command exit with 2.
- [ ] **Step 5: implement**, run again, all pass.
- [ ] **Step 6: commit** `feat(cli): add the motion command and the provenance of results`.

### Task 2: `motion-record`: the interface, the file recorder and the tee

**Files:**
- Create: `crates/motion-record/{Cargo.toml,README.md,src/lib.rs,src/error.rs,src/file.rs,src/tee.rs}`,
  `tests/{support/mod.rs,recorder.rs,file.rs,dependencies.rs}`
- Modify: `Cargo.toml` (`motion-record = { path = "crates/motion-record" }`), `Cargo.lock`

**Interfaces — produces** (as in §5):

```rust
pub trait Recorder: Send {
    fn step(&mut self, step: &Step) -> Result<(), RecordError>;
    fn finish(self: Box<Self>, reason: EndReason) -> Result<(), RecordError>;
}
pub enum RecordError { File { path: PathBuf, source: FormatError },
                       Viewer(Box<dyn std::error::Error + Send + Sync>), Dead }
impl FileRecorder { pub fn create(path: impl Into<PathBuf>, header: &Header) -> Result<Self, RecordError>; }
impl Tee { pub fn new(recorders: Vec<Box<dyn Recorder>>) -> Self; }
```

- Dependencies: `motion-formats` and `thiserror`; dev: `tempfile`, `cargo_metadata`.
- `FileRecorder` wraps a private `Recording<W: Write>` with the dead state, so that unit tests can give
  it a writer that fails. `create` checks the header first with
  `EpisodeWriter::new(std::io::sink(), header)`, then creates the folders, then opens with
  `create_new(true)`. When writing the header fails, the error is returned and the file stays.
- `finish` of the writer flushes the `BufWriter`. Dropping the recorder, dead or not, leaves the
  steps so far in the file.
- An empty `Tee` accepts everything.

- [ ] **Step 1: failing tests.**
  - `recorder.rs`, `// AC: MP-04.1`: `a_loop_needs_only_the_interface`: a function
    `run(recorder: Box<dyn Recorder>, steps)` drives a stand-in that counts steps and keeps the
    reason. A `Tee` of two stand-ins gets every step in both; when the second fails in `step`, the
    first still has that step, the error is the second's, the next `step` and `finish` are `Dead` and
    no stand-in is finished; when the first fails in `finish`, the second is finished and the first's
    error returned; an empty `Tee` works.
  - `dependencies.rs`, `// AC: MP-04.1`: `nothing_but_the_command_line_depends_on_the_viewer`: with
    `cargo metadata` (`--locked --offline`, all kinds of dependencies), no path leads from
    `motion-record` or from any workspace crate but `motion-viewer` and `motion-cli` to `rerun` or
    `motion-viewer`. The walk is a function over the graph, tested once on a small made-up graph with
    a forbidden path, so the test cannot pass because nothing is there yet.
  - `file.rs`, `// AC: MP-04.2`: `an_episode_reads_back_bit_for_bit`, with NaN with a payload,
    infinities and -0.0 in the steps: compare the re-encoded bytes. Also: missing folders are created;
    an existing path is refused with `File` and its content unchanged; an invalid header leaves no file;
    a refused step (wrong number) makes `Dead` of the next `step` and of `finish`, and the file then
    reads as `Incomplete` with the steps before it; dropped without `finish` likewise; 0 steps and
    `finish` give a whole episode; a path below a file gives `File` with that path.
  - Unit tests in `file.rs` of `src` with a failing writer: fails in the middle of a step, in the end
    record, and only in `flush` (each an error, then dead).
- [ ] **Step 2: run them**, they fail to compile. **Step 3: implement**, all pass.
- [ ] **Step 4: commit** `feat(viewer): add the recorder interface and the file recorder`.

### Task 3: `motion-viewer`: shapes and ground, without rerun

**Files:**
- Create: `crates/motion-viewer/{Cargo.toml,README.md,src/lib.rs,src/picture.rs,src/picture/pose.rs,src/picture/ground.rs}`,
  `tests/ground_rapier.rs`
- Modify: `Cargo.toml` (`motion-viewer = { path = "crates/motion-viewer" }`), `Cargo.lock`

**Interfaces — produces:**

```rust
pub struct Pose { pub position: [f32; 3], pub rotation: [f32; 4] }
impl Pose { pub fn drawable(position: [f32; 3], rotation: [f32; 4]) -> Option<Pose>; } // finite, length > 0, scaled to 1
pub struct CapsulePlacement { pub length: f32, pub radius: f32, pub offset: [f32; 3], pub rotation: [f32; 4] }
pub fn capsule_placement(axis: Axis, half_length: f32, radius: f32) -> CapsulePlacement;
pub struct TileId { pub x: i32, pub z: i32 }                  // Ord, Hash; negative on a flat ground
pub struct Tile { pub id: TileId, pub positions: Vec<[f32; 3]>, pub normals: Vec<[f32; 3]>, pub triangles: Vec<[u32; 3]> }
pub struct GroundTiles { … }
impl GroundTiles {
    pub fn new(ground: &Ground) -> Result<Self, FormatError>;
    /// The tiles within 2 m of (x, z) that were not returned before.
    pub fn near(&mut self, x: f32, z: f32) -> Vec<Tile>;
}
```

- Capsule (§6.2): length `2·half_length`, offset `-half_length` along the axis, rotation
  X `[0, √½, 0, √½]`, Y `[-√½, 0, 0, √½]`, Z the identity.
- Tiles (§6.4): `ceil(2 / cell)` cells per side, at least 1 (with a tolerance of 1e-3, so a cell of
  0.1 gives 20 and not 21); a bumpy ground starts at `-size/2` and its last tile may be smaller; a
  flat ground has 1 m cells at height 0, its tile (0, 0) starting at the origin, up to 10 km
  (decision 9). Distance is from the point to the square of the tile, in x and z, 2 m included.
  Indices are computed in `f64`; a point that is not finite gives no tile.
- Triangles `(p00, p10, p01)` and `(p10, p11, p01)`, `p10` one further in z; normals point up and come
  from central differences of the whole grid, one-sided at its edge.

- [ ] **Step 1: failing tests.** Unit tests: `Pose::drawable` with NaN, infinity, length 0, length 2,
  1e30; the two ends of a capsule are at ±`half_length` on each axis after rotation and offset;
  the first `near(0, 0)` on a flat ground gives the 4 tiles around the origin and the second none; a
  path away and back adds no tile twice; NaN and 1e38 give none; a cell of 3 m gives tiles of one cell;
  4096 cells of 0.01 m give tiles of 200 cells; a ground of 5 cells of 0.5 m has a last tile of 1 cell;
  a point 10 m beyond the edge gives none; two neighbouring tiles have equal positions and normals on
  their common edge; every normal has length 1 and `y > 0`.
  `ground_rapier.rs`, `// AC: MP-04.2`: `the_triangles_are_those_of_rapier`: the triangles of all tiles
  of a bumpy ground equal, as a set with a tolerance of 1e-5, those of a `rapier3d` height field with
  the same heights and size.
- [ ] **Step 2: run them**, they fail. **Step 3: implement**, all pass.
- [ ] **Step 4: commit** `feat(viewer): cut the ground near a path into tiles`.

### Task 4: `motion-viewer`: the picture of a step

**Files:**
- Create: `crates/motion-viewer/src/picture/{painter.rs,arrows.rs}`, `tests/{support/mod.rs,picture.rs}`
- Modify: `crates/motion-viewer/src/{lib.rs,picture.rs}`, `src/error.rs` (create)

**Consumes** (P03): `motion_formats::kinematics::part_poses(&Body, root_position, root_rotation,
&[[f32; 4]]) -> Result<Vec<PartPose>, KinematicsError>`, joint rotations in `body.joints` order;
`angles::rotation_from_angles(&[f32], &Joint)`.

**Interfaces — produces:**

```rust
pub struct Arrow { pub origin: [f32; 3], pub vector: [f32; 3] }
pub struct Picture {
    pub seconds: f64, pub step: i64,
    pub body: Vec<Option<Pose>>, pub ghost: Vec<Option<Pose>>,   // in part order; None is not shown
    pub helper: Option<Arrow>, pub contacts: Vec<Arrow>,
    pub helper_share: Option<f64>, pub follow: Option<[f32; 3]>,
    pub tiles: Vec<Tile>, pub notes: Vec<String>,
}
pub struct Painter { … }
impl Painter {
    pub fn new(header: &Header) -> Result<Self, ViewerError>;      // header.validate() first
    pub fn start(&mut self) -> Picture;                            // seconds 0, step -1, no ghost, no arrows
    pub fn step(&mut self, step: &Step) -> Result<Picture, ViewerError>;
}
pub enum ViewerError { Format(FormatError), StepDoesNotFit { step: u32 }, … }  // later tasks add variants
```

- Seconds `(n + 1) / steps_per_second` in `f64`. Weight = Σ mass · |gravity| in `f64`, or 1,000 N
  without gravity. Helper arrow: from the pelvis + 0.4 m along world X, `force / weight` long, none
  for a force of 0. Contact arrow: `normal · impulse · steps_per_second / weight` from the point, which
  is also where the green point is drawn. Values are computed in `f64` and checked after the
  conversion to `f32`: what is not finite is left out and noted (decision 7).
- `follow` is the pelvis's x and z with y = 0, `None` while they are not finite. The pelvis is
  `Body::pelvis()`, never `parts[0]`.
- A step whose `parts` or `targets` have the wrong length, or whose contact names a missing part, is
  `StepDoesNotFit`: this recorder may be fed without a file recorder beside it.
- A note reads ``body `arm`: not finite from step 12`` (`ghost`, `helper force`, `contacts`,
  `helper share` alike).

- [ ] **Step 1: failing tests** (`tests/picture.rs`), on the example doll in its rest pose:
  `// AC: MP-04.2` `targets_of_zero_give_the_rest_pose` (ghost = the rest positions of the parts, 1e-5);
  `// AC: MP-04.2` `targets_equal_to_the_pose_lay_the_ghost_on_the_body` (bend every joint, the
  shoulder with its `frame` included, build the parts with `part_poses`, tolerance 1e-4);
  `// AC: MP-04.2` `the_helper_arrow_is_one_metre_for_the_weight` (37.5 kg · 9.81);
  `// AC: MP-04.2` `a_contact_arrow_has_the_same_scale`. Also: a body whose pelvis is `parts[2]` and
  whose joints are listed child first; no gravity; gravity along x; force 0 and no contacts; a
  downward force gives share 0; NaN in the pelvis, in one part, in one target (only the ghost below
  that joint disappears), in the force, in one contact; a part finite again is back and noted once;
  values of 1e38; the three lengths that do not fit; `start` with step -1; 30 and 60 steps per second.
- [ ] **Step 2: run them**, they fail. **Step 3: implement**, all pass.
- [ ] **Step 4: commit** `feat(viewer): turn steps into pictures with a ghost`.

### Task 5: `motion-viewer`: the rerun recorder and the layout

**Files:**
- Create: `crates/motion-viewer/src/{rerun_recorder.rs,shapes.rs,layout.rs}`, `tests/rerun_recorder.rs`
- Modify: `src/lib.rs`, `src/error.rs`, `crates/motion-viewer/Cargo.toml`, `Cargo.toml`
  (`rerun = { version = "=0.47.0", default-features = false, features = ["sdk"] }`), `Cargo.lock`

**Interfaces — produces:**

```rust
pub enum Side { A, B }                                        // roots `/a` and `/b`
impl RerunRecorder {
    pub fn new(stream: rerun::RecordingStream, side: Side, header: &Header) -> Result<Self, RecordError>;
    pub fn finish_cut_off(self) -> Result<(), RecordError>;   // decision 10
}
impl Recorder for RerunRecorder { … }                          // its errors are RecordError::Viewer(ViewerError)
pub fn layout(names: &[(Side, String)]) -> rerun::blueprint::Blueprint;
```

- Entities and looks as in §6.2: body solid `(90, 150, 230)`; ghost `FillMode::Solid` with
  `(255, 170, 40)` and alpha 70; helper arrow red `(230, 40, 40)`, radius 0.015; contacts green
  `(40, 200, 80)`, arrows with radius 0.01 and points with radius 0.02 as two archetypes on one
  entity; ground `Mesh3D` with albedo `(120, 120, 110)`, static, at `ground/<x>_<z>`; `helper_share`
  as `Scalars`; the text log at `<root>/log`. `ViewCoordinates::RIGHT_HAND_Y_UP` is static on the root.
- `new` logs the start picture. Rows go through one private function `row(path, time, &impl AsComponents)`
  over `record_row` (decision 2), with `time` as a duration and `step` as a sequence; static rows have
  an empty `TimePoint`. Nothing outside it writes to the stream.
- A part that disappears gets `Clear::flat` once, and shape and transform again when it is back
  (decision 1). Arrows, contacts and the share are cleared once when they end.
- Entity paths are built from `EntityPathPart`s, never parsed from text.
- After an error the recorder is dead. `finish` logs `ended: <reason> after <n> steps`, then calls
  `flush_with_timeout(10 s)`; a failure is `ViewerError::Flush`.
- `layout`: a `Vertical` of a `Horizontal` with one `Spatial3DView` per side (name `A: <name>`, origin
  `/a/follow`, contents `/a/**`) and a `TimeSeriesView` `Helper share` with `/a/plots/**` and
  `/b/plots/**`, row shares 4 to 1; the time panel has the timeline `time`.

- [ ] **Step 1: failing tests**, with `RecordingStreamBuilder::memory()` and the chunks of the
  messages: `// AC: MP-04.2` `a_recording_holds_every_entity_of_the_spec` (body, ghost, helper,
  contacts, ground, plot, follow, log); the timelines are exactly `time` and `step`, `start` at step -1
  and time 0; `log_time` is absent; a part with NaN in steps 1 and 2 of 4 has a `Clear` at step 1, one
  only, and its shape again at step 3; no float in any chunk is NaN or infinite for that episode;
  part names `arm/left`, `arm left` and `Ärm` give three entities directly below `body`; two recorders
  of different `steps_per_second` on one stream write below `/a` and `/b`; a step that does not fit
  gives `Viewer`, then `Dead`; `// AC: MP-04.4` `two_episodes_get_two_views`: the messages of
  `layout` with two names hold two 3D views, with both names and origins; a recorder moved to another
  thread between steps writes the right times.
- [ ] **Step 2: run them**, they fail. **Step 3: implement**, all pass. `cargo deny --locked check`
  passes with the exceptions of #13 and without a change to `deny.toml`.
- [ ] **Step 4: commit** `feat(viewer): show an episode in rerun`.

### Task 6: `motion-viewer`: replaying files and starting the viewer

**Files:**
- Create: `crates/motion-viewer/src/{replay.rs,launch.rs}`, `tests/{replay.rs,version.rs}`
- Modify: `src/lib.rs`, `src/error.rs`, `crates/motion-viewer/Cargo.toml`, `Cargo.toml`
  (`re_log_encoding = { version = "=0.47.0", default-features = false, features = ["decoder"] }`, a
  dev-dependency), `Cargo.lock`

**Interfaces — produces:**

```rust
pub struct Shown { pub path: PathBuf, pub steps: u32, pub end: Option<EndReason> } // None: cut off
/// Writes one or two episodes into the recording `out`.
pub fn write_rrd(first: &Path, second: Option<&Path>, out: &Path) -> Result<Vec<Shown>, ViewerError>;
pub const RERUN_VERSION: &str = "0.47.0";
pub fn viewer_command(rrd: &Path) -> std::process::Command;    // uvx --from rerun-sdk==0.47.0 rerun <rrd>
pub fn open_viewer(rrd: &Path) -> Result<(), ViewerError>;     // waits; NoUvx, ViewerFailed { status }
```

- New variants of `ViewerError`: `Episode { path, source: FormatError }`, `Record { path, source: RecordError }`,
  `Save { path, message }`, `NoUvx` (its text says that `uv` is needed, where to get it,
  `https://docs.astral.sh/uv/`, and that `--save` works without it), `ViewerFailed`.
- `write_rrd` creates missing folders, writes to a temporary file beside `out` (decision 4), builds the
  stream with `.enabled(true)`, `with_default_blueprint(layout(…))` and `.save(…)`, streams the steps
  without collecting them, closes the stream (`finalize_deferred_sinks`, then drop) so that the file is
  complete and Windows can rename it, checks that the file ends with rerun's footer, since errors of
  the writer thread at that moment are lost, and renames it.
- Names of the views are the file names of the episodes. `Incomplete` after the header ends the episode
  as cut off; `Incomplete` inside the header, or any other error, is `Episode` and `out` is untouched.

- [ ] **Step 1: failing tests.** `// AC: MP-04.3` `an_episode_becomes_an_rrd`: the example episode, the
  `.rrd` decodes with `re_log_encoding` and holds the entities; `// AC: MP-04.4`
  `two_episodes_share_one_recording`: 3 and 5 steps, both roots, one store, two 3D views; the same file
  twice; an episode cut after 2 steps gives `end: None` and 2 steps; one cut in the header, an empty
  one, one of version 2 and a missing one give `Episode` with the path, and an `out` that existed is
  unchanged and no other file is left in the folder; 0 steps; an old `out` is replaced; an `out` in a
  missing folder; `// AC: MP-04.3` `the_viewer_is_started_through_uvx`: program and arguments of
  `viewer_command` for a path with spaces; a private function with the program name gives `NoUvx` for a
  program that does not exist. `RERUN=off` is tested in Task 7, where a process has its own environment.
  `version.rs`: `RERUN_VERSION` equals the version of `rerun` in `Cargo.lock`, read with `toml`.
- [ ] **Step 2: run them**, they fail. **Step 3: implement**, all pass.
- [ ] **Step 4: commit** `feat(viewer): replay one or two episode files`.

### Task 7: `motion replay`

**Files:**
- Create: `crates/motion-cli/src/commands/replay.rs`, `crates/motion-cli/tests/replay.rs`
- Modify: `crates/motion-cli/{Cargo.toml,README.md,src/commands.rs}`, `Cargo.lock`

**Consumes:** `write_rrd`, `open_viewer`, `Shown` of Task 6; `Command` of Task 1.

`motion replay <EPISODE> [SECOND] [--save <FILE.rrd>]` (§7). `--save` with another extension than
`rrd` (any case) is an error before anything is read. An episode cut off is a `tracing::warn!` that
names the file and the number of steps. Without `--save` the recording is `replay.rrd` in a
`tempfile::TempDir`, which is closed explicitly after the viewer ended, also when it failed. It logs
before the first start that `uvx` may download the viewer (about 200 MB).

- [ ] **Step 1: failing tests** that run the binary: `// AC: MP-04.3`
  `replay_saves_a_recording` (exit 0, the file starts with the magic bytes of an `.rrd` and is not
  empty), again with `RERUN=off` in its environment; `// AC: MP-04.4` with two episodes; file names with
  spaces; a cut episode exits 0 and stderr has the warning with the number; a missing file exits 1 and
  names it; `--save` onto a copy of the episode itself exits 1 and leaves its bytes as they were;
  without `--save` and with an empty `PATH` it exits 1 and names `uv` and `--save`.
- [ ] **Step 2: run them**, they fail. **Step 3: implement**, all pass.
- [ ] **Step 4: commit** `feat(cli): add motion replay`.

### Task 8: Look at it

**Files:** Modify: `crates/motion-viewer/README.md`, `crates/motion-record/README.md`,
`crates/motion-viewer/examples/synthetic_episodes.rs` (create), `docs/status.md`

- [ ] **Step 1:** an example program that writes two synthetic episodes of 30 s with the example doll:
  the pelvis walks a circle over the bumpy ground, the joints follow their targets at 60 %, with helper
  force and contacts; in the second, one part is NaN from second 5 to 10.
- [ ] **Step 2:** `motion replay` them with `--save`, one and both. Open each in a headless viewer
  (`uvx --from rerun-sdk==0.47.0 rerun <file> --headless --window-size 1600x1000 --port <free port>`),
  take the picture after about 8 s with `rerun.experimental.ViewerClient(addr).save_screenshot(file)`,
  and stop that viewer. Look for: body and ghost apart, red arrow beside the pelvis, green contacts,
  ground around the body, two views, the plot, and no part at the origin while it is NaN.
- [ ] **Step 3:** run `motion replay` once with a window; it ends when the window is closed and the
  temporary folder is gone.
- [ ] **Step 4:** the READMEs: what each crate is for, who may depend on it, how to record, `motion replay`, and
  that the rerun viewer sends anonymous usage data by default and
  `uvx --from rerun-sdk==0.47.0 rerun analytics disable` turns it off. `docs/status.md`: under "Needs
  Jann" the command to check on Windows.
- [ ] **Step 5: commit** `docs(viewer): describe the recorders and the replay`.
