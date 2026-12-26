# P10 Imitation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the human doll learns with PPO inside Rapier to follow the walk clip on flat ground, on bumps
and under shoves while its helper is taken away in steps; `motion train imitation` and
`motion eval imitation` give Jann the full run and the numbers of R3.

**Architecture:** a new task `motion_tasks::imitation` drives the doll through `motion_drive::Driver`
and adds the policy's correction to the clip's targets. The trainer gets an optional `[curriculum]`
table: it measures the success of each segment and rebuilds the environments with the next `level` at a
checkpoint. `motion eval imitation` plays the newest passed checkpoint with the same task code on the
ten fixed scenes, and both controllers on 40 generated ones, and writes `docs/results/r3.json`.

**Tech Stack:** Rust 1.99.1, `rapier3d` 0.36.1 through `motion-sim`, `motion-drive`, `motion-clips`,
`motion-metrics`, `motion-env`, `motion-policy`, `motion-record`, `rand_chacha`, `serde`, `sha2` (through
`motion-drive`), `rayon`, `clap`; Python 3.14, the P06 trainer (`rsl_rl` 6.1.0), pytest. No new
dependency from outside the workspace.

**Spec:** `docs/specs/phases/P10-imitation.md` ("the spec"; §n is its section n) and decision 0016.
`docs/contracts/{body,clip,scene,layout,episode,results}.md` bind too, as written.

## Files and areas this phase touches

- New: `crates/motion-tasks/src/imitation.rs`, `src/imitation/**`, shared modules of `motion-tasks` (Task 1),
  `configs/imitation.toml`, `layouts/imitation.v1.json`, `tests/tasks/**` (imitation files),
  `crates/motion-cli/src/commands/eval/**`, `crates/motion-cli/tests/{eval_imitation.rs,fixtures/imitation-*}`,
  `crates/motion-drive/examples/synthetic_clips.rs`, `crates/motion-drive/src/sweep/results.rs`
- Changed: `motion-tasks` (standing: only moves), `motion-metrics`, `motion-drive`, `motion-cli`,
  `motion-bridge` (one line, `make_task`), `python/motion_trainer/**`, their READMEs and tests,
  `docs/status.md`, this plan
- Protected and not changed on this branch: `docs/**` outside plans/status/results, `crates/motion-formats/**`,
  `.github/**`, `xtask/**`, `gate/**`, `[workspace.lints]`, `[tool.ruff]`. No contract changes (§6).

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

**MP-10 Imitation**
- MP-10.1 A tracking task on the walk clip: reward for pose, velocity, end effectors and root, with
  a cost for helper force; the helper starts at the best P08 setting.
- MP-10.2 A curriculum moves from flat ground to bumps to shoves, by success.
- MP-10.3 `motion train imitation` and `motion eval imitation` are the commands for Jann's full run
  and write the measures of R3 on the same fixed scenes as P08.

**Rules for every task**

- Tests first (superpowers:test-driven-development). A Rust test that proves an AC has `// AC: MP-10.n`
  directly above `#[test]`; a Python test `# AC: MP-10.n` directly above `def test_…`. Never remove,
  weaken or retag an existing test.
- Library code: no `unwrap`, `expect`, `panic`, `print`, `allow`; every public item documented; clippy
  pedantic is an error; `#[expect(…, reason = "…")]` only with a real reason. Files below 400 lines,
  functions below 50. Errors are typed and name the key, file or part; `anyhow` only in `motion-cli`.
- Engineering directive 1: a shared part knows nothing of a task; a reward term is one function and one
  line in `TERMS`; a task is one module plus one line in each registry.
- Physics tests use tolerances; determinism tests compare bits. Tests need no fetched clips: they use the
  synthetic walk of `crates/motion-drive/tests/drive/synthetic.rs` (included with `#[path]`) and say so.
  A test with the real clip is `#[ignore = "needs data"]` and reads `MOTION_DATA` or `data/`.
- Paths through `std::path`/`pathlib`; LF in files we write.
- No number, weight or setting is changed to make a result look better (hard rule 8); nothing is ever
  tuned on the scenes of §5.8.
- Commits: Conventional Commits, scopes `tasks`, `drive`, `metrics`, `bridge`, `trainer`, `cli`; subject at
  most 72 characters; footers `Refs: MP-10.n`, `Phase: P10`,
  `Co-Authored-By: Claude Code <noreply@anthropic.com>`.
- Before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo nextest run -p <crates touched> --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`;
  for Python changes `uv run --locked ruff format --check`, `uv run --locked ruff check`,
  `uv run --locked pytest <files touched>`. Subagents never push.
- **Jann's R2 run trains on this machine while P10 is built.** Until the controller says it has ended:
  `CARGO_BUILD_JOBS=4` for every cargo command, `cargo nextest run -j 4`, no timing measurement, and
  nothing in `D:\Projects\theos-motion-poc` outside this worktree is touched.

## Review Focus

Inputs the spec implies that are easy to miss; each has a test in the task named.

- `from` just below the end of the cycle, and an episode across many wraps: targets, `clip_joint_*` and
  reference stay continuous, one step apart (Task 4).
- A clip angle beyond an axis limit with a correction of either sign: the target moves only inward (Task 6).
- `configs/imitation.toml` trained from a checkout whose body file has CRLF line ends: same hash; an
  edited body or clip is refused with both hashes (Task 3).
- A resume from a checkpoint whose level had just been passed, and from one without `curriculum.json`:
  the next level, and a clear refusal (Task 7).
- `motion eval imitation` when no checkpoint was passed, and with `--checkpoint` naming one that was not:
  it plays, warns, and the file says by which rule (Task 10).

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. **How `level` reaches the task.** The settings already have a key `levels` (the list), so
   `make_task(…, level=k, levels=n)` adds one key `curriculum = {"level": k, "levels": n}` to the config
   text. The imitation task requires it; `standing` refuses it as an unknown key. A settings mapping
   that already holds `curriculum` is refused.
2. **A level without shoves** leaves its key `shove_speed` out: TOML has no null. Forgetting it by
   accident after a level with shoves breaks the rule that the fastest shove never falls, so it is refused.
   A level's keys: `ground_height = [low, high]`, `shove_speed = [low, high]` (optional), `helper_factor`.
3. **Draw order** of `reset(seed)`, from one `ChaCha8Rng::seed_from_u64(seed)`: body (friction, masses,
   motors), delay, ground height, ground seed (`u64`, drawn on flat ground too), time in the clip, shoves.
4. **The walked path** is centred by its start and end: `position = -(P(from+T) - P(from))/2`, horizontal.
   The check of §5.2 samples the path of `from = 0` at every step: every point within
   `ground_size/2 - 4 m` in x and z.
5. **Hands** are the parts with the role `Striker`, **feet** those with `Foot`, in body order. The task
   refuses a body without exactly two feet and at least one hand (the layout has two foot contacts).
6. **"Relative to the pelvis"** in the reward is the difference of positions in world axes, as in P07 §5.6.
7. **Order of endings** in a step: broken, fell, lost.
8. **An evaluation episode** (reset to a stage) has no delay, no `lost` and no 100 m rule: it ends as in
   `motion_drive::episode::run`, by a fall, a broken state or the scene's length.
9. **The ten fixed scenes and the best setting of R1** come from the plan file `scenes/r1.sweep.ron`, a
   constant path: its `grid_scenes` are the group `bumps`, the punch scene is left out of `walks`, and those
   of `other_scenes` that have shoves are the group `shoves`. The damping of the best setting is no
   condition in `r1.json`, and the plan has its ratio. The command needs both files to agree: every
   setting of the grid has its values, and the chosen share equals `best_helper_share`.
10. **Conditions in `r3.json`:** the values of a group have exactly `controller` and `scenes` (and `part`
    where P07 adds it). `level`, `helper_factor`, `level_passed` and the training values have `task`, `run`,
    `checkpoint`, `checkpoint_rule` (`"newest passed"`, `"newest, none passed"`, `"named"`), the last three also
    the training conditions of P09. No evaluation speed is written: no value may depend on `--threads`.
11. **`curriculum.success` may be 0** ("always passed" in the pytest of §5.9), up to 1.
12. **`motion eval <unknown>`** keeps its exit code 1 and the list of known tasks, through clap's external
    subcommand, so the existing test stays as it is.
13. **The synthetic clips for Python and the CLI** are files made once by an example program and committed
    as fixtures: `sin` of the standard library may differ between systems, and a run's config holds the
    clip's hash. They are formulas, not motion data (G8), and say so in `source.title` and a README.

---

### Task 1: The parts both tasks share leave `standing`

**Files:**
- Create: `crates/motion-tasks/src/{limits.rs,config.rs,numbers.rs,broken.rs,layout_terms.rs,parts.rs}`
- Modify: `crates/motion-tasks/src/{lib.rs,standing.rs,standing/{episode,layout,settings}.rs}`, `Cargo.toml`
- Test: unit tests in the new modules

**Interfaces:**
- Produces:
  ```rust
  // limits: the ranges of MP-09.1; standing::settings re-exports `Limits` and `LIMITS`
  pub struct Limits { … } pub const LIMITS: Limits;
  // config: reading settings, with the full dotted key in every error
  pub fn from_json<T: DeserializeOwned>(text: &str) -> Result<T, TaskError>;
  pub fn from_value<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, TaskError>;
  pub fn from_training_config<T: DeserializeOwned>(text: &str) -> Result<T, TaskError>; // [env.args.settings]
  pub fn episode_steps(episode_seconds: f64, steps_per_second: u32) -> Result<u32, TaskError>;
  pub fn refuse(key: &str, message: String) -> TaskError;
  // numbers
  pub fn check_length(task: &str, what: &str, expected: usize, found: usize) -> Result<(), EnvError>;
  pub fn make_finite(numbers: &mut [f32]) -> bool;
  // broken
  pub const MAX_DISTANCE: f64 = 100.0;
  pub fn is_out_of_bounds(step: &Step) -> bool; // is_broken(step) or a part beyond MAX_DISTANCE
  // layout_terms
  pub fn term(name: &str, unit: Unit, components: Vec<String>, description: &str) -> Observation;
  pub fn xyz() -> Vec<String>; pub fn axis_names(body: &Body) -> Vec<String>; // "left_shin_x", …
  // parts
  pub fn with_role(body: &Body, role: Role) -> Vec<usize>;
  pub fn first_with_role(body: &Body, role: Role, name: &str) -> Result<usize, TaskError>;
  pub fn read_body(path: &Path) -> Result<(String, Body), TaskError>; // the text and the body
  ```

- [ ] **Step 1:** run `cargo nextest run -p motion-tasks --locked` and note the count: the same tests pass
  unchanged at the end.
- [ ] **Step 2: failing unit tests** of the new functions: `from_json` names `a.b` for a missing nested key;
  `episode_steps(20.01, 60)` is refused and `episode_steps(20.0, 60)` is 1200; `check_length` names the task;
  `make_finite` turns NaN and ±∞ into 0 and reports it; `with_role(human, Role::Foot)` has 2 places and
  `Role::Striker` 2.
- [ ] **Step 3: move** the code out of `standing`; its public names stay (re-exports), its error texts too.
  `motion-tasks` gets the workspace dependency `motion-clips` and the `f64` feature of `glam` when Task 4 needs them, not here.
- [ ] **Step 4: run**: every old test passes unchanged, `layouts/standing.v1.json` still matches, and
  `cargo nextest run -p motion-tasks -p motion-cli --locked` is green.
- [ ] **Step 5: commit** `refactor(tasks): share what every task needs`, `Refs: MP-10.1`.

---

### Task 2: What the metrics and the driver offer to a task

**Files:**
- Modify: `crates/motion-metrics/src/{lib.rs,sliding.rs,joint_error.rs,helper.rs}`,
  `crates/motion-drive/src/{lib.rs,clips.rs,episode.rs,sweep.rs,sweep/{best,values}.rs}`
- Create: `crates/motion-drive/src/sweep/results.rs`
- Test: `crates/motion-metrics/tests/metrics/{sliding,joint_error,helper}.rs`,
  `crates/motion-drive/tests/drive/{results.rs,episode.rs}`

**Interfaces:**
- Produces:
  ```rust
  // motion-metrics (the metrics themselves use these, so there is one definition)
  /// Whether the part `foot` touches the ground in `step`.
  pub fn touches_ground(step: &Step, foot: usize) -> bool;
  /// The slide in m of `foot` from `before` to `now` (P07 §5.5); 0 unless it touches in both.
  pub fn step_slide(before: &Step, now: &Step, foot: usize) -> f64;
  /// The joints of a body as P07 §5.6 compares them.
  pub struct JointPlaces { … }
  impl JointPlaces {
      pub fn of(body: &Body) -> Option<Self>;           // None without a pelvis
      /// The error of every joint in m, relative to the pelvis, in the order of the joints.
      pub fn errors<'a>(&'a self, own: &'a [PartPose], clip: &'a [PartPose]) -> impl Iterator<Item = f64> + 'a;
  }
  /// The weight in N of `body` under `gravity`.
  pub fn weight_of(body: &Body, gravity: [f32; 3]) -> f64;
  /// The upward and the sideways share of `weight` in `step`, as fractions.
  pub fn helper_shares(step: &Step, weight: f64) -> (f64, f64);
  // motion-drive
  pub fn clips::sha256_hex(bytes: &[u8]) -> String;
  pub fn clips::load_same(scene, body, data, hashes: &[ClipHash]) -> Result<Vec<LoadedClip>, DriveError>;
  pub fn episode::set_up(stage: &Stage, settings: &PhysicsSettings) -> Result<(Driver, World), DriveError>;
  pub fn episode::reference_of(stage: &Stage, driver: &Driver) -> Result<Option<Reference>, DriveError>;
  pub fn episode::header(stage: &Stage, setup: &Setup<'_>, start: &[PartState]) -> Header;
  /// The best setting of a finished sweep, by the rule of P08 §5.6.
  pub struct BestOfResults { pub setting: Setting, pub helper_share: f64 }
  pub fn sweep::best_of_results(results: &Results, plan: &Plan) -> Result<BestOfResults, DriveError>;
  ```
  `best_of_results` takes, for each setting of `plan.grid.settings()`, the values whose conditions equal
  `setting.conditions()`, applies `best`, and refuses (new `DriveError::R1Results { problem }`): a question other
  than R1, a setting without values, no usable setting, or a `best_helper_share` that is absent or
  differs in bits from the chosen one's share.

- [ ] **Step 1: failing metrics tests**, `// AC: MP-10.1`: on the synthetic episodes the tests have, the sum of
  `step_slide` over the steps of one footstep equals `foot_sliding` × `footsteps` / 1000 within 1e-12;
  it is 0 when the foot touches only in `now`; with two contacts of impulses 3 and 1 it is their weighted
  slide. The mean of `JointPlaces::errors` × 100 equals `joint_error`. `helper_shares` of a downward force
  is `(0, …)`.
- [ ] **Step 2: failing drive tests**: `// AC: MP-10.1` `best_of_results` on `docs/results/r1.json` with
  `scenes/r1.sweep.ron` gives hip 0.9, stiffness 2000, damping 200, 450, 400, 400 and the file's
  `best_helper_share`; each refusal above on an edited copy, in memory. `episode::header` still gives the
  header that `run` records.
- [ ] **Step 3: run**: fails. **Step 4: implement**, with the metrics refactored to use the public
  functions; every existing test of both crates passes unchanged.
- [ ] **Step 5: commit** in two: `refactor(metrics): offer the measures of one step`,
  `feat(drive): find the best setting in the results of r1`.

---

### Task 3: Settings, levels and the files of a run

**Files:**
- Create: `crates/motion-tasks/src/imitation.rs` (module list only), `src/imitation/{settings.rs,levels.rs,files.rs}`,
  `configs/imitation.toml`
- Modify: `crates/motion-tasks/src/{lib.rs,error.rs}`
- Test: `crates/motion-tasks/tests/tasks/{imitation_settings.rs,imitation_files.rs,main.rs}`

**Interfaces:**
- Consumes: Task 1's `config`, `LIMITS`; Task 2's `sha256_hex`, `load_same`, `best_of_results`.
- Produces:
  ```rust
  #[serde(deny_unknown_fields)] pub struct Settings {
      pub body: String, pub body_sha256: String, pub data: String, pub clip: String, pub clip_sha256: String,
      pub episode_seconds: f64, pub ground_size: f64, pub friction: Range, pub mass_scale: Range,
      pub motor_scale: Range, pub delay_steps: StepRange, pub shove_interval: Range, pub lost: LostLimits,
      pub helper: HelperSettings, pub reward: BTreeMap<String, TermSettings>, pub levels: Vec<Level> }
  pub struct LostLimits { pub distance: f64, pub below: f64, pub angle: f64 }
  pub struct TermSettings { pub weight: f64, pub sigma: Option<f64> }
  pub struct Level { pub ground_height: Range, pub shove_speed: Option<Range>, pub helper_factor: f64 }
  impl Settings { pub fn from_json; pub fn from_training_config; pub fn check; } // as standing's
  /// What the bridge gives: the settings and the level to play, from 1.
  pub struct Request { pub settings: Settings, pub level: usize }
  impl Request { pub fn from_json(text: &str) -> Result<Self, TaskError>; } // Decision 1
  pub const MAX_GROUND_HEIGHT: f64 = 0.05; pub const CELL: f32 = 0.25;
  impl Level { pub fn helper(&self, full: &HelperSettings) -> Option<HelperSettings>; } // limits × factor; None at 0
  // files
  pub struct Files { pub body: Body, pub clip: LoadedClip }
  impl Files { pub fn load(settings: &Settings, root: &Path) -> Result<Self, TaskError>; }
  // error: BodyChanged { path, expected, found }, Drive(DriveError) (transparent)
  ```
  The check that `reward` names exactly the terms of `TERMS`, and that `sigma` is given exactly for the tracking
  terms and is above 0, uses a list `TERM_NAMES: &[(&str, bool /* tracking */)]` in `settings.rs`; Task 5 makes
  `TERMS` the only home and derives it.

- [ ] **Step 1: failing tests**, each `// AC: MP-10.1`: `configs/imitation.toml` has the values of §5.5 and §5.6
  and reads the same as TOML and as JSON; its `[helper]` equals `best_of_results(r1.json, r1.sweep.ron)` put on
  the helper of `walk-bumps-1` (`Setting::helper`); its `clip_sha256` equals the one in `data/LICENSES.md` for
  `clips/walk.clip.json`, its `body_sha256` the hash of the body file. Refused by name: an unknown and a
  missing key at each depth (`lost.anlge`, `helper.damping`, `reward.fall`, `levels[2].helper_factor`), a
  missing and an unknown reward term, a `sigma` missing on `root_position` or present on `fall`, a range
  beyond `LIMITS`, a hash that is not 64 lower-case hex digits, `ground_size` that is not a whole number of
  cells. `Request`: `curriculum` missing, `level` 0 or above `levels`, `levels` other than the list's length.
- [ ] **Step 2: failing tests** of the levels, each `// AC: MP-10.2`: the 12 levels of §5.6 with their numbers
  (heights 0; 0–0.025; 0.02–0.05 …; shoves none, 0.3–0.8, 0.3–1.5; factors 1,1,1,1,1,0.8,0.6,0.45,0.3,0.2,0.1,0);
  refused, one test per rule: an empty list; a height above 0.05; a shove speed outside 0.3–1.5; the
  highest ground falls; the fastest shove falls, also by leaving `shove_speed` out; the factor rises; the
  factor does not start at 1; a factor outside 0–1. `Level::helper` scales the three limits only.
- [ ] **Step 3: failing tests** of the files, `// AC: MP-10.1`: a body file rewritten with CRLF loads; one with
  an edited mass is refused, the message has both hashes; a changed clip likewise; a missing clip names
  its path; a data folder with a space works.
- [ ] **Step 4: implement**, and `configs/imitation.toml`: `name = "imitation"`, seed 0, cpu, `torch_threads = 4`,
  the training table of §5.7 (`hidden = [256, 256, 128]`, `value_coef = 1.0`, `max_grad_norm = 1.0`,
  `reward_scale = 1.0`, `checkpoint_every = 200`), `[curriculum] levels = 12, success = 0.9`,
  `iterations = 2400` with a comment that Task 11 sets it.
- [ ] **Step 5: run**: pass. **Step 6: commit** `feat(tasks): read the settings and levels of imitation`.

---

### Task 4: The clip as a reference, and the layout `imitation` v1

**Files:**
- Create: `crates/motion-tasks/src/imitation/{reference.rs,layout.rs,observe.rs}`, `layouts/imitation.v1.json`
- Modify: `crates/motion-tasks/Cargo.toml` (`motion-clips`, glam `f64`; dev: `tempfile`)
- Test: `crates/motion-tasks/tests/tasks/{imitation_reference.rs,imitation_layout.rs,imitation_observe.rs}`

**Interfaces:**
- Consumes: `motion_drive::Driver::{track, end_of}`, `motion_clips::part_states`, `BodyFrame`, Task 1's `layout_terms`.
- Produces:
  ```rust
  /// The clip at one time: the state of every part, level as the track is.
  pub struct Moment { pub parts: Vec<PartState> }
  pub fn moment(driver: &Driver, body: &Body, seconds: f64) -> Result<Moment, TaskError>;
  /// The clip's motor targets at the end of `step`: those `Driver::drive` gives.
  pub fn targets(driver: &Driver, body: &Body, step: u32) -> Vec<Target>;
  pub const CORRECTION_SPAN: f32 = 0.5; pub const LAYOUT_NAME: &str = "imitation"; pub const LAYOUT_VERSION: u32 = 1;
  pub fn layout(body: &Body) -> Layout; // §5.3: 183 numbers, 32 corrections of ±0.5 on every axis, uncut
  /// What the observation is written from.
  pub struct View<'a> { pub now: &'a Step, pub last_action: &'a [f32], pub clip_now: &'a [PartState], pub clip_next: &'a [Target] }
  pub struct Observer { … }
  impl Observer { pub fn new(body: &Body) -> Result<Self, TaskError>; pub fn size(&self) -> usize;
                  pub fn write(&self, view: &View<'_>, out: &mut [f32]); }
  ```

- [ ] **Step 1: failing tests**, each `// AC: MP-10.1`, on the synthetic walk. Reference: `moment` at time 0 is
  `Driver::start()` on flat ground; its velocities match the central difference of its positions within
  0.02 m/s; with `from` one step before the end of the cycle, positions of consecutive steps over 3
  cycles never jump by more than speed·dt + 1 mm; `targets(step)` equals what `Driver::drive(step)` fills, in bits.
- [ ] **Step 2: failing tests** of the layout: names, sizes, units and order of §5.3, 183 and 32,
  `check_exported(&layout(&human), Path::new("layouts"))`; the action limits are ±0.5 also where the axis
  limit is nearer. Of the observation: each term on a state with a known answer; doll = clip gives offset
  0, rotation `[1,0,0,0,1,0]` and the clip's own pelvis velocity; a doll 0.2 m behind and yawed 90° gives the
  offset in its own frame; negating any quaternion changes nothing; turning doll and clip together by a
  yaw of 1.1 rad and moving both changes nothing (within 1e-4); `foot_contacts` is 1 only for a ground
  contact of that foot; a relative rotation of 179.9° is finite and has unit columns.
- [ ] **Step 3: implement** (rotations through `motion_clips::rotation`), export the layout once, commit it.
- [ ] **Step 4: run**: pass. **Step 5: commit** `feat(tasks): observe the doll against the clip`.

---

### Task 5: Reward terms and the "lost" rule

**Files:**
- Create: `crates/motion-tasks/src/imitation/{reward.rs,lost.rs}`; split `reward/{tracking.rs,costs.rs}` if above 300 lines
- Modify: `src/imitation/settings.rs` (names from `TERMS`)
- Test: `crates/motion-tasks/tests/tasks/{imitation_reward.rs,imitation_lost.rs}`

**Interfaces:**
- Consumes: Task 2's metrics functions, Task 4's `Moment`.
- Produces:
  ```rust
  /// What stays the same over an episode.
  pub struct Fixed { … } // pelvis, hands, feet, JointPlaces, weight in N, full torque limit, step length
  impl Fixed { pub fn new(body: &Body, full: &HelperSettings, physics: &PhysicsSettings) -> Result<Self, TaskError>; }
  pub struct State<'a> { pub fixed: &'a Fixed, pub before: Option<&'a Step>, pub now: &'a Step,
      pub clip: &'a [PartState], pub action: &'a [f32], pub last_action: &'a [f32], pub terminated: bool }
  pub enum Kind { Tracking(fn(&State<'_>) -> f64 /* e² */), Plain(fn(&State<'_>) -> f64) }
  pub struct Term { pub name: &'static str, pub kind: Kind }
  pub const TERMS: &[Term]; // the 14 of §5.5, tracking first, in the order of its two tables
  pub struct Weighted { … } // weight and sigma per term, in TERMS order
  impl Weighted { pub fn of(settings: &BTreeMap<String, TermSettings>) -> Result<Self, TaskError>;
                  pub fn write(&self, state: &State<'_>, out: &mut [f32]); }
  pub fn is_lost(limits: &LostLimits, doll: &PartState, clip: &PartState) -> bool;
  ```

- [ ] **Step 1: failing tests**, each `// AC: MP-10.1`, one per term with a hand-made state. At the clip's own
  state every tracking term is its weight. `root_position` 0.3 m away: weight·e⁻¹. `root_rotation` 0.4 rad: e⁻¹,
  the same for `-q`. `joint_position`: equals `exp(-mean(errors²)/0.15²)` with `JointPlaces::errors`; moving the
  whole doll changes nothing. `body_rotation`, `body_velocity` (one part 1 m/s off: mean over 15 parts),
  `body_angular_velocity` likewise. `end_effectors`: both feet 5 cm higher changes nothing, both feet 5 cm
  sideways gives `exp(-(2·0.05²/4)/0.1²)`, a hand higher does count. `helper_up`: weight/2 up → −0.5, a downward
  force → 0; `helper_side` (3, 4) N → −5/weight; `helper_torque` at the full limit → −1, and 0 with a full
  limit of 0. All three 0 without a helper. `foot_slide`: equals `step_slide/dt` summed over the feet, at
  most 2 per foot, 0 without a step before. `foot_scrape`: −1 per touching foot whose clip foot is faster than
  1 m/s horizontally, 0 at exactly 1 and for a foot in the air. `action_rate`, `fall` as in `standing`.
- [ ] **Step 2: failing tests** of `is_lost`: each limit just inside and just outside (distance horizontal
  only; `below` only downward: a doll 1 m above is not lost; `angle` for both signs of the quaternion).
- [ ] **Step 3: implement**; the names of §5.5 come from `TERMS` in the settings check too.
- [ ] **Step 4: run**: pass. **Step 5: commit** `feat(tasks): reward the doll for following the clip`.

---

### Task 6: The environment

**Files:**
- Create: `crates/motion-tasks/src/imitation/{episode.rs,correction.rs,generated.rs}`; fill `src/imitation.rs`
- Test: `crates/motion-tasks/tests/tasks/{imitation.rs,imitation_episode.rs,imitation_stage.rs,imitation_generated.rs,imitation_real.rs}`

**Interfaces:**
- Consumes: Tasks 1–5; `episode::set_up`, `randomise::body`, `shoves::schedule`, `Delay`, `FallRule`.
- Produces:
  ```rust
  /// The target of an axis: clip + correction, within the limits or the clip's own angle beyond them;
  /// a correction of 0 gives the clip's angle bit for bit.
  pub fn corrected(clip: f32, correction: f32, limits: &Limits) -> f32;
  pub enum Ending { Survived, Fell, Broken, Lost }
  /// What every environment of a level shares.
  pub struct Task { … }
  impl Task { pub fn new(settings: Settings, level: usize, files: Files) -> Result<Self, TaskError>; }
  pub struct Imitation { … }
  impl Imitation {
      pub fn new(task: Arc<Task>) -> Result<Self, TaskError>;
      /// Starts `stage` as it is: its body, no delay, never lost (Decision 8).
      pub fn reset_to(&mut self, stage: Stage, observation: &mut [f32]) -> Result<(), EnvError>;
      pub fn stage(&self) -> Option<&Stage>; pub fn delay_steps(&self) -> Option<u32>;
      pub fn last_step(&self) -> &Step; pub fn ending(&self) -> Option<Ending>; pub fn start(&self) -> &[PartState];
      pub fn driver(&self) -> Option<&Driver>;
  }
  impl Environment for Imitation { … }
  pub fn factory(config: &str) -> Result<Factory, EnvError>; pub fn factory_at(config: &str, root: &Path) -> …;
  // generated: §5.8 item 3
  pub const GENERATED: u32 = 40; pub const GENERATED_SEED: u64 = 9100;
  /// `generated-shoves-01` … `-40`: `base` with a ground seed and a shove schedule of its own.
  pub fn generated(base: &Scene, body: &Body, steps_per_second: u32) -> Result<Vec<Scene>, TaskError>;
  ```
  Scene `i` draws from `ChaCha8Rng::seed_from_u64(episode_seed(GENERATED_SEED, 0, i))`: the ground seed, then
  the shoves with `LIMITS.shove_speed` and `LIMITS.shove_interval`; `scene.seed` is that episode seed.

- [ ] **Step 1: failing tests**, `// AC: MP-10.1`: `conformance::check(&factory_at(json, root))` for levels 1, 5
  and 12 with `episode_seconds = 2`. **A correction of 0 is P08's doll:** `reset_to` the synthetic
  `walk_scene` (flat), and one with bumps and shoves, stepped with zeros for 300 steps, equals
  `motion_drive::episode::run` on the same stage in every step's parts, targets, helper and contacts, in bits,
  and ends alike. `corrected`: inside the limits it adds; at a limit it stops; a clip angle beyond `max`
  with a positive correction stays, with a negative one moves inward; −0.0 stays −0.0 with correction 0.
- [ ] **Step 2: failing tests** of the episode, `// AC: MP-10.1`: the same seed gives the same stage and 100
  equal observations, also after another episode; `from` lies in the cycle, both ends reached within 2 %
  over 500 seeds; the start is the clip's pose (raised on bumps) and the path's middle is within 5 cm of
  the origin; settings whose path does not fit (`ground_size = 24`) are refused by `ground_size`; with a
  delay of 1 a correction shows in `last_step().targets` one step later while the clip's part does not lag;
  the first observation has `last_action` 0 after an episode with non-zero actions; a doll pushed 1.1 m off
  ends `Terminated`, `Lost`, with the fall reward; `reset_to` the same never ends `Lost`; non-finite and
  100 m as in `standing` (`Broken`); 20 s end `Truncated`.
- [ ] **Step 3: failing tests** of the levels, `// AC: MP-10.2`: over 100 seeds each, a level's scene has flat
  ground or a height in its range with cell 0.25 and size 48, no shoves or speeds in its range, and the
  helper's limits times its factor, none at 0; the ground's and the parts' friction are the drawn one.
- [ ] **Step 4: failing tests** of `generated`, `// AC: MP-10.3`: 40 valid scenes, the same twice, all ground
  seeds and schedules different, everything else as `walk-shoves-1`, shoves within MP-09.1, names pass
  `check_scene_names`. A golden test pins ground seed and first shove of scenes 1 and 40.
- [ ] **Step 5: implement** the step in the order of §5.4: `Driver::drive` from the last states; the due
  correction added; `World::step`; judge (Decision 7); the clip's moment at `(n+1)·dt`; rewards; observation.
  Two `Step` buffers are swapped, so the slide has the step before.
- [ ] **Step 6:** `imitation_real.rs`, `#[ignore = "needs data"]`, `// AC: MP-10.1`: with the real walk and
  `configs/imitation.toml`, level 1 with zero corrections equals `episode::run` in bits for 600 steps, and
  the path fits.
- [ ] **Step 7: run**: pass, and the ignored ones with `--run-ignored only`. **Step 8: commit**
  `feat(tasks): add the imitation environment`.

---

### Task 7: The curriculum in the trainer

**Files:**
- Create: `python/motion_trainer/src/motion_trainer/curriculum.py`
- Modify: `python/motion_trainer/src/motion_trainer/{config,envs,loop,log,run_folder}.py`, `python/motion_trainer/README.md`
- Test: `tests/trainer/{test_curriculum.py,test_config.py,test_checkpoints.py,test_log.py}`,
  `tests/trainer/support/trainer_levels.py`

**Interfaces:**
- Produces:
  ```python
  @dataclass(frozen=True)
  class CurriculumConfig: levels: int; success: float          # Config.curriculum: CurriculumConfig | None = None
  # curriculum.py: no torch, no environment
  @dataclass(frozen=True)
  class Segment: level: int; success: float | None; episodes: int; passed: bool   # the JSON of curriculum.json
  def judge(level: int, timed_out: int, episodes: int, num_envs: int, success: float) -> Segment: ...
  def next_level(segment: Segment | None, levels: int) -> int: ...                # 1 without a segment
  # envs
  def create(config: EnvConfig, extra: Mapping[str, int] | None = None) -> VectorEnv: ...
  # run_folder
  RunFolder.save_checkpoint(..., curriculum: Segment | None = None); Checkpoint.curriculum() -> Segment
  # log: Iteration.level: int | None = None, written as "level" after "mean_length" only when it is set
  ```
  The factory gets `level=…, levels=…` as extra keyword arguments. `[env.args]` with a key `level` or `levels`
  beside a `[curriculum]` is a `ConfigError`.

- [ ] **Step 1: failing tests**, `# AC: MP-10.2`, of `curriculum.py`: 9 of 10 at 0.9 with `num_envs` 10 passes, 8 of 10
  does not; 9 of 9 does not (too few episodes); 0 episodes: `success` None, not passed, also at limit 0; the
  next level rises by one, stays when not passed, stays on the last.
- [ ] **Step 2: failing tests** of config, log and folder: the table is optional; `levels = 0`, `success = 1.1`, an
  unknown key are refused by path; `curriculum.json` holds exactly `level`, `success`, `episodes`, `passed` and
  round-trips; a log line has `level` only with a curriculum.
- [ ] **Step 3: failing tests** of the loop, `# AC: MP-10.2`, with `trainer_levels.make(num_envs, level, levels)`, a
  deterministic environment (state from the seed and level only) whose share of time-outs a table in the
  test sets per level: the levels of the segments are 1, 1, 2, 3, 3 for a table that passes level 1 on its
  second segment; environments are closed when they are rebuilt and not rebuilt while the level stays;
  another layout, reward terms or physics on level 2 stops the run and names what differs; **a run cut
  after the checkpoint that passed level 1, and one crashed in the middle of level 2, resumed, equal the whole
  one bit for bit** (`assert_same_run`, and equal `curriculum.json` files); a checkpoint without
  `curriculum.json` is refused on resume by path; `--iterations` past the end goes on from the right level.
  `# AC: MP-10.2` a run without the table writes the same files and log keys as before (compare names and keys
  with a literal list).
- [ ] **Step 4: implement.** The session's environment becomes replaceable; the old one is closed before the
  new one is built, and an error in between leaves nothing open. `_Episodes` counts ended and timed-out
  episodes of the segment. Each checkpoint logs level, success and whether it passed.
- [ ] **Step 5: run** `uv run --locked pytest tests/trainer`: pass. README: the table, the file, the log key, the
  sentence on difficulty lost at resume. **Step 6: commit** `feat(trainer): raise the level of a run by success`.

---

### Task 8: The bridge serves `imitation`; training through P05 and P06

**Files:**
- Create: `crates/motion-drive/examples/synthetic_clips.rs`,
  `crates/motion-cli/tests/fixtures/imitation-data/{README.md,clips/walk.clip.json,clips/cross_right.clip.json}`,
  `tests/tasks/{imitation-tiny.toml,test_imitation_training.py}`
- Modify: `crates/motion-bridge/{src/tasks.rs,python/motion_bridge/__init__.py,README.md}`,
  `crates/motion-cli/src/commands/train.rs` (one line), `tests/tasks/{conftest.py,tasks_support.py}`
- Test: those, and the unit tests of `train.rs`

**Interfaces:**
- Produces: `make_task(num_envs, task, settings, threads=None, level=None, levels=None)` (Decision 1; one of the two
  without the other is a `ValueError`); the fixture folder as `data` of all synthetic runs.

- [ ] **Step 1:** the example writes both synthetic clips to a folder given as argument; run it, commit the
  files. A test, `// AC: MP-10.3`, in `motion-drive`: the committed files load and their samples equal
  `synthetic::{walk, punch}` within 1e-5 at 50 times.
- [ ] **Step 2: failing tests**, `# AC: MP-10.1`: `make_task(4, "imitation", settings, level=1, levels=2)` gives 183
  observations, 32 actions and the 14 reward terms; without `level` the error names `curriculum`; `standing`
  with a level is refused. `# AC: MP-10.2` (§5.9): `cli.main([imitation-tiny.toml])` (8 envs, 24 steps, 4
  iterations, `checkpoint_every = 2`, episodes of 0.5 s, two levels, `success = 0.0`, `hidden = [16]`) on the
  synthetic walk ends with `curriculum.json` of levels 1 and 2, both passed, and log lines with levels 1, 1, 2, 2.
  Rust, `// AC: MP-10.3`: `motion train imitation` starts `motion-train configs/imitation.toml`.
- [ ] **Step 3: implement.** **Step 4: run** `uv run --locked pytest tests/tasks tests/bridge`: pass.
- [ ] **Step 5: commit** `feat(bridge): train the imitation task`.

---

### Task 9: `motion eval` gets one subcommand per task

**Files:**
- Modify: `crates/motion-cli/src/commands/eval.rs` (the enum), `src/commands.rs`; move to
  `eval/{standing.rs,standing/{play,values}.rs}`; `eval/run_folder.rs`
- Create: `eval/{training.rs,checkpoints.rs}`
- Test: `crates/motion-cli/tests/eval.rs` unchanged; unit tests moved with their code

**Interfaces:**
- Produces:
  ```rust
  /// `S`: the settings of the task, read by `settings`.
  pub struct RunFolder<S> { pub settings: S, pub checkpoint: (u64, PathBuf), pub training: Training, … }
  pub fn read<S>(run: &Path, task: &str, settings: fn(&str) -> Result<S, TaskError>,
                 choose: impl FnOnce(&[(u64, PathBuf)]) -> anyhow::Result<(u64, PathBuf)>) -> anyhow::Result<RunFolder<S>>;
  // checkpoints
  pub fn newest_or_named(found, named: Option<u64>) -> anyhow::Result<(u64, PathBuf)>;
  #[derive(Deserialize)] pub struct Segment { pub level: usize, pub success: Option<f64>, pub episodes: u64, pub passed: bool }
  pub enum Rule { NewestPassed, NewestNonePassed, Named }
  pub fn newest_passed_or_named(found, named) -> anyhow::Result<(u64, PathBuf, Segment, Rule)>;
  // training: the three train_* values with their conditions, used by both tasks
  pub fn training_values(base: &BTreeMap<String, ConditionValue>, folder: &RunFolder<S>) -> Vec<Measure>;
  ```

- [ ] **Step 1: failing unit tests**, `// AC: MP-10.3`: of checkpoints 2 (level 1, passed), 4 (level 2, passed), 6
  (level 3, not passed) the choice is 4; none passed: 6 with `NewestNonePassed`; `--checkpoint 6`: `Named`; a
  missing or malformed `curriculum.json` names its path.
- [ ] **Step 2: refactor.** `cargo nextest run -p motion-cli --locked` passes with `tests/eval.rs` untouched, the
  unknown task and `--threads 0` cases included. `motion eval --help` lists the tasks.
- [ ] **Step 3: commit** `refactor(cli): give eval one subcommand per task`.

---

### Task 10: `motion eval imitation`

**Files:**
- Create: `crates/motion-cli/src/commands/eval/imitation.rs`, `eval/imitation/{scenes.rs,play.rs,values.rs}`,
  `tests/tasks/make_imitation_fixture.py`, `crates/motion-cli/tests/fixtures/imitation-run/**`
- Modify: `crates/motion-cli/README.md`
- Test: `crates/motion-cli/tests/eval_imitation.rs`, unit tests in the new files

**Interfaces:**
- Consumes: Tasks 2, 3, 6, 9.
- Produces: the command of §5.8 with `--run`, `--checkpoint`, `--r1` (default `docs/results/r1.json`), `--threads`,
  `--record`, `--out`, and
  ```rust
  pub enum Controller { Policy, R1Best }
  pub struct Job { pub controller: Controller, pub stage: Stage }     // helper already set
  pub struct Played { pub controller: Controller, pub scene: String, pub totals: Totals }
  pub struct Groups { … } // scene name -> groups it counts in (Decision 9)
  ```

- [ ] **Step 1:** `make_imitation_fixture.py` trains `imitation-tiny.toml` like `make_eval_fixture.py` and writes the
  run folder; its config names the data folder `data`. The tests build a working folder with
  `bodies/`, `scenes/`, `docs/results/r1.json` and the synthetic `data/`, and start the binary there.
- [ ] **Step 2: failing tests**, each `// AC: MP-10.3`: the command writes a file that `results::load` accepts, question
  R3, with exactly the groups of §5.8 (`policy`: `bumps`, `walks`, `shoves`, `generated-shoves`, the ten names;
  `r1_best`: `generated-shoves`), every value of P07 in each, and `r1_best_helper_share`, `level`, `helper_factor`,
  `level_passed`, the training values; `episodes` is 5, 9, 3, 40, 1 per group. One and four threads give equal
  files but for `command`. The newest passed checkpoint is chosen; with `passed` edited to false everywhere the
  newest, a warning, and the rule in the file. `--record` writes ten episodes named after the scenes whose
  header has the plain body and the level's helper; `motion measure` on them gives the values of each scene in bits.
  Nothing is written and no episode played when: `--out` exists, the clip's or body's hash differs, a scene
  is missing, `r1.json` has no usable setting. Unit: the policy's stage differs from the scene file in the
  helper only; both controllers get equal generated scenes but for the helper; at factor 0 it has none.
- [ ] **Step 3: implement.** Both controllers run in one `rayon` pool; the policy through `Imitation::reset_to`
  and `Policy::act`, `r1_best` through `episode::run`; totals through `Totals::of` with `StrikeMode::Search`
  and `episode::reference_of`. A generated or fixed scene name equal to a group's name is refused.
- [ ] **Step 4: run**: pass; `cargo nextest run -p motion-cli --locked` too. If the 90 episodes take over 60 s in a
  debug build, report the time instead of cutting scenes. **Step 5: commit** `feat(cli): evaluate the imitation task`.

---

### Task 11: The smoke run, the starting values and the run for Jann (controller)

**Files:** Modify: `configs/imitation.toml`, `docs/status.md`, `crates/motion-tasks/README.md`

Runs in the session, not in a subagent, and only once R2 has ended.

- [ ] **Step 1:** `cargo nextest run --workspace --locked --run-ignored only` for the tests of this phase that need data.
- [ ] **Step 2:** probes on training episodes only: `configs/imitation.toml` with fewer iterations, at most 15
  minutes each, on Windows. Read return, episode length, success, level, each reward term, steps per second.
  Change weights, σ and the numbers of §5.2 and §5.6 only for a reason seen there; each change is a `Ruling:`.
- [ ] **Step 3:** the final smoke run of at most 15 minutes with the committed values, then `motion eval imitation`
  on it into the scratch folder, as a check of the command. The numbers go into the PR, not to `docs/results/`.
- [ ] **Step 4:** set `iterations` to the multiple of 200 nearest to 10 hours at the measured speed, at least
  2400, with the speed in a comment.
- [ ] **Step 5:** "Runs for Jann" gets both commands, the expected time, the run folder and the `--resume` line.
- [ ] **Step 6: commit** `feat(tasks): set the full run of imitation`.

## Coverage of the spec

| Spec | Task | Spec | Task |
|---|---|---|---|
| §5.1 code, shared parts | 1, 3–6, 8 | §5.6 settings, levels | 3, 6 |
| §5.2 episode | 5 (lost), 6 | §5.7 curriculum, config | 3, 7, 8, 11 |
| §5.3 layout, correction | 4, 6 | §5.8 evaluation | 2, 6, 9, 10 |
| §5.4 step | 6 | §5.9 training, smoke | 8, 11 |
| §5.5 reward | 2, 5 | §7 tests | in every task |
