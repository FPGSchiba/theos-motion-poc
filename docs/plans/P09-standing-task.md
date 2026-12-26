# P09 Standing Task Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the human doll learns with PPO inside Rapier, without a helper, to stand while it is
shoved on randomised bodies and ground; `motion train standing` and `motion eval standing` give Jann
the full run and the numbers of R2.

**Architecture:** a new crate `motion-tasks` holds the shared parts (`ranges`, `randomise`, `shoves`,
`delay`, `observe`) and the task `standing`, which implements `motion_env::Environment` on top of
`motion_sim::World`. The bridge registers it in one line and gains `make_task`, which turns the
config's `[env.args.settings]` table into the task's JSON config text. `motion train` starts
`uv run motion-train` as a child under `process-wrap`; `motion eval` plays the exported ONNX with
`motion-policy` in Rust, on the same task code, and writes `docs/results/r2.json`.

**Tech Stack:** Rust 1.99.1, `rapier3d` 0.36.1 through `motion-sim`, `motion-drive` (`Shoves`),
`motion-metrics` (`FallRule`), `motion-env`, `motion-policy` (`tract`), `motion-record`, `rand` +
`rand_chacha` (`ChaCha8Rng`), `serde`/`serde_json`/`toml`, `rayon`, `process-wrap` 11.1 (job object /
process group), `ctrlc`, `sysinfo` (tests); Python 3.14 with the P06 trainer (`rsl_rl` 6.1.0) and pytest.

**Spec:** `docs/specs/phases/P09-standing-task.md` ("the spec"; §n is its section n) and decision 0015.
`docs/contracts/{body,scene,layout,episode,results}.md` bind too, as written.

## Files and areas this phase touches

- New: `crates/motion-tasks/**`, `configs/standing.toml`, `layouts/standing.v1.json`, `tests/tasks/**`,
  `crates/motion-cli/src/commands/{train.rs,train/,eval.rs,eval/}`, `crates/motion-cli/tests/{train.rs,eval.rs}`,
  `crates/motion-cli/tests/fixtures/standing-run/**` (synthetic)
- Changed: `crates/motion-bridge/{Cargo.toml,src/tasks.rs,python/motion_bridge/__init__.py}`,
  `crates/motion-cli/{Cargo.toml,src/commands.rs}`, root `Cargo.toml` (`[workspace.dependencies]` only),
  `Cargo.lock`, `uv.lock` only if a lock refresh needs it, `docs/status.md`, this plan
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

**MP-09 Standing task**
- MP-09.1 A task with reward, termination and randomisation (friction 0.4–1.2, mass ±15 %, motor
  strength ±15 %, control delay 0–33 ms, shoves of 0.3–1.5 m/s every 3–8 s) trains through P05 and
  P06 with no helper.
- MP-09.2 A smoke run of under 15 minutes shows a rising return in CI.
- MP-09.3 `motion train standing` and `motion eval standing` are the commands for Jann's full run and
  write the measures of R2.

**Rules for every task**

- Tests first (superpowers:test-driven-development). A Rust test that proves an AC has `// AC: MP-09.n`
  directly above `#[test]`; a Python test `# AC: MP-09.n` directly above `def test_…`.
- Library code: no `unwrap`, `expect`, `panic`, `print`, `allow`; every public item documented; clippy
  pedantic is an error; `#[expect(…, reason = "…")]` only with a real reason. Files below 400 lines,
  functions below 50. Errors of `motion-tasks` are `TaskError` (`thiserror`); its texts name the key,
  file or part. `anyhow` only in `motion-cli`. Logging with `tracing` / `logging`.
- Engineering directive 1: a shared part knows nothing of standing; a reward term is one function and
  one line in the task's list; a task is one module plus one line in each registry.
- Engineering directive 2: use the crate the step names; custom code only where the spec says so.
- Physics tests use tolerances; determinism tests compare bits. Tests need no clips.
- Paths through `std::path`/`pathlib`; LF in files we write; child processes stopped as whole trees.
- No number, weight or setting is changed to make a result look better (hard rule 8). Weights may be
  set from probes before Jann's full run (§5.5); the values and why go into the ledger and the PR.
- Commits: Conventional Commits, scopes `tasks` (motion-tasks, configs, layouts, tests/tasks), `bridge`,
  `cli`; at most 72 characters; footers `Refs: MP-09.n`, `Phase: P09`,
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo nextest run -p <crates touched> --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`;
  for Python changes `uv run --locked ruff format --check`, `uv run --locked ruff check`,
  `uv run --locked pytest <files touched>`. Subagents never push.

## Review Focus

Inputs the spec implies that are easy to miss; each has a test in the task named.

- A delay of 2 steps right after `reset`: the first two steps drive the rest pose, `last_action` is 0
  in the first observation, and nothing of the previous episode leaks into the new one (Task 4).
- A shove schedule whose last shove starts in the final 6 steps: it is kept and cut by the episode's
  end, never one that starts after the end; the first shove is never before 3 s (Task 2).
- An episode ending with a non-finite state or a part beyond 100 m: `Terminated`, every number written
  finite, and `motion eval` counts it as `broken`, not as a fall or a survival (Tasks 4, 8).
- `motion eval` with `--threads 1` and `--threads 4`, and on a run folder resumed after the chosen
  checkpoint: the same values, and the throughput counts only log lines up to that checkpoint (Task 8).
- Ctrl+C or an error in `motion train` on Windows while `uv` runs Python: no process of the tree is left
  (Task 7).

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. **Draw order** of `reset(seed)`, from one `ChaCha8Rng::seed_from_u64(seed)`: friction, the mass factor
   of every part in body order, the motor factor of every axis in axis order, the delay, then the shoves
   (gap, speed, direction per shove, in time order). A new draw is appended at the end, so old seeds keep
   their episodes.
2. **Motor factor per axis** multiplies `stiffness`, `damping` and `max_torque` of that `JointAxis`.
3. **Joint velocity** of axis `i`: `ω_rel = ω_child − ω_parent` (world), expressed in the joint frame
   `R_parent · f` (f = `joint.frame` or identity): `v = (R_parent·f)⁻¹ · ω_rel`, component
   `axis.index()`. A test compares it with the finite difference of `joint_angles` over one step.
4. **Chest tilt** `cos θ` is the world `y` of the chest's local `y` axis (the rest pose has identity
   rotations, so local `y` is up there).
5. **Episode length in steps** is `episode_seconds × steps_per_second`; a value that is not a whole
   number of steps is refused by name.
6. **Exit codes of `motion train`:** the child's code; a child ended by a signal gives 1; Ctrl+C gives
   130 after the tree is stopped.
7. **Ctrl+C on Unix:** the child is in its own process group, so the terminal's Ctrl+C does not reach it;
   `ctrlc` sets a flag and the wait loop (`try_wait` every 100 ms) kills the group. On Windows the job
   object's kill-on-close stops the tree also when the parent dies by Ctrl+C.
8. **The evaluation loop lives in `motion-cli`** (`commands/eval/`): `motion-tasks` stays free of
   `motion-policy`, and the loop is wiring of policy, task and recorder.
9. **Throughput from the log:** `train_env_steps` is `env_steps` of the log line of the checkpoint's
   iteration; the two rates divide it by the sums of `collect_seconds + learn_seconds` and of
   `collect_seconds` over the lines up to that iteration.
10. **The pytest of the built commands** builds `motion` with `cargo build --locked -p motion-cli` and
    takes the path from `--message-format=json-render-diagnostics`; the python check has the toolchain.

---

### Task 1: The crate `motion-tasks`, ranges and settings

**Files:**
- Create: `crates/motion-tasks/{Cargo.toml,README.md}`, `src/{lib.rs,error.rs,ranges.rs,standing.rs}`,
  `src/standing/settings.rs`, `configs/standing.toml`
- Modify: root `Cargo.toml` (`motion-tasks` path dep; `rand`, `rand_chacha`, `process-wrap`, `ctrlc` pins,
  newest releases, checked with `cargo deny --locked check`)
- Test: `crates/motion-tasks/tests/tasks/{main.rs,settings.rs}`, unit tests in `ranges.rs`

**Interfaces:**
- Produces:
  ```rust
  pub enum TaskError { Settings { key: String, message: String }, Body { path: PathBuf, source: FormatError },
                       Sim(#[from] SimError), Format(#[from] FormatError), ShovedPart(#[from] DriveError) }
  /// A closed range `[low, high]`, deserialised from a two-element array.
  pub struct Range { pub low: f64, pub high: f64 }
  impl Range {
      /// Refuses non-finite ends, `low > high`, or ends outside `limit` (the AC's range), naming `key`.
      pub fn check(&self, key: &str, limit: Range) -> Result<(), TaskError>;
      pub fn draw(&self, rng: &mut ChaCha8Rng) -> f64; // `low` when low == high
  }
  pub struct StepRange { pub low: u32, pub high: u32 } // same, whole numbers, draw inclusive
  // standing::settings
  #[serde(deny_unknown_fields)] pub struct Settings { pub body: String, pub episode_seconds: f64,
      pub friction: Range, pub mass_scale: Range, pub motor_scale: Range, pub delay_steps: StepRange,
      pub shove_speed: Range, pub shove_interval: Range, pub reward: Weights }
  #[serde(deny_unknown_fields)] pub struct Weights { pub alive: f64, pub upright: f64, pub height: f64,
      pub still: f64, pub pose: f64, pub action_rate: f64, pub fall: f64 }
  impl Settings {
      pub fn from_json(text: &str) -> Result<Self, TaskError>;        // the factory's config text
      pub fn from_training_config(text: &str) -> Result<Self, TaskError>; // a whole config.toml: [env.args.settings]
      pub fn episode_steps(&self, steps_per_second: u32) -> Result<u32, TaskError>;
  }
  pub const LIMITS: … // friction [0.4,1.2], mass_scale [0.85,1.15], motor_scale [0.85,1.15],
                      // delay_steps [0,2], shove_speed [0.3,1.5], shove_interval [3.0,8.0]
  ```
  Both parsers use `serde_path_to_error`, so a message names the full key (`reward.fall`).

- [ ] **Step 1: failing tests** in `settings.rs`, each `// AC: MP-09.1`: `configs/standing.toml` parsed by
  `from_training_config` equals the same table turned into JSON (via `toml::Table` → `serde_json::Value`)
  and parsed by `from_json`, with the values of spec §5.6; an unknown key (`frictoin`, `reward.extra`) is
  refused naming it; a missing key (`shove_speed`, `reward.fall`) is refused naming it; `friction = [0.3, 1.2]`,
  `delay_steps = [0, 3]`, `shove_interval = [2.0, 8.0]` are refused naming the key; `[0.5, 0.4]` and a NaN
  weight or a negative weight are refused; a narrower range (`friction = [0.6, 0.6]`) is accepted;
  `episode_seconds = 20.01` is refused by `episode_steps(60)`, 20 gives 1200. Unit tests of `Range::draw`:
  1000 draws stay inside and come within 1 % of both ends; `[x, x]` gives `x`.
- [ ] **Step 2: run** `cargo nextest run -p motion-tasks --locked`: fails to compile.
- [ ] **Step 3: implement** the crate (deps: `motion-formats`, `motion-sim`, `motion-drive`, `motion-metrics`,
  `motion-env`, `serde`, `serde_json`, `serde_path_to_error`, `toml`, `rand`, `rand_chacha`, `thiserror`,
  `tracing`; `[lints] workspace = true`) and `configs/standing.toml` with every key of §5.7 and §5.6:
  `name = "standing"`, `seed = 0`, `device = "cpu"`, `torch_threads = 4`, `[env] factory = "motion_bridge:make_task"`,
  `num_envs = 1024`, `[env.args] task = "standing"`, `[env.args.settings]` as §5.6, `[train] steps_per_env = 24`,
  `checkpoint_every = 200`, `iterations = 2000` (placeholder until Task 10; a comment says so),
  `reward_scale = 1.0`, `[ppo]` γ 0.99, λ 0.95, clip 0.2, epochs 5, minibatches 4, learning_rate 1e-3,
  desired_kl 0.01, entropy_coef 0.01, value_coef 1.0, max_grad_norm 1.0, `[network] hidden = [128, 128, 128]`,
  `activation = "elu"`. Check the key names against `python/motion_trainer/src/motion_trainer/config.py`.
- [ ] **Step 4: run** the tests: pass. `cargo deny --locked check` passes.
- [ ] **Step 5: commit** `feat(tasks): add the tasks crate and the standing settings`.

---

### Task 2: Randomised body and ground, the shove schedule, the delay queue

**Files:**
- Create: `crates/motion-tasks/src/{randomise.rs,shoves.rs,delay.rs}`
- Test: `crates/motion-tasks/tests/tasks/{randomise.rs,shoves.rs,delay.rs}`

**Interfaces:**
- Consumes: Task 1's `Range`, `StepRange`.
- Produces:
  ```rust
  // randomise: the shared ranges of a body, independent of any task
  pub struct BodyRanges { pub friction: Range, pub mass_scale: Range, pub motor_scale: Range }
  pub struct Randomised { pub body: Body, pub friction: f32 }
  /// Draws friction, then one mass factor per part, then one motor factor per axis (Decision 1, 2);
  /// sets `friction` on every part. The result passes `body::validate`.
  pub fn body(base: &Body, ranges: &BodyRanges, rng: &mut ChaCha8Rng) -> Result<Randomised, TaskError>;
  pub fn total_mass(body: &Body) -> f64;
  // shoves
  pub struct ShoveRanges { pub speed: Range, pub interval: Range }
  /// The scene shoves of one episode: gaps of `interval` seconds from the start, each starting before
  /// `steps`; speed and an evenly spread horizontal direction; part "chest", 6 steps,
  /// `F = M·Δv/(6·dt)` with `M` = `total_mass(body)`.
  pub fn schedule(ranges: &ShoveRanges, body: &Body, steps: u32, step_seconds: f64,
                  rng: &mut ChaCha8Rng) -> Vec<Shove>;
  pub const SHOVE_PART: &str = "chest"; pub const SHOVE_STEPS: u32 = 6;
  // delay
  pub struct Delay { … }
  impl Delay {
      /// A queue of `steps` rest targets (all zeros) for `axes` axes.
      pub fn new(steps: u32, axes: usize) -> Self;
      /// Pushes this step's targets and returns the ones that are due now.
      pub fn push(&mut self, targets: &[f32]) -> &[f32];
  }
  ```

- [ ] **Step 1: failing tests**, each `// AC: MP-09.1`: over 500 seeds the friction, every part's mass
  ratio and every axis's stiffness/damping/max_torque ratio stay in the range and reach within 2 % of both
  ends; the three motor values of one axis share one factor; every part has the drawn friction;
  the same seed gives equal bodies twice, two seeds differ. Shoves: over 500 seeds the first start is at
  ≥ 3 s and ≤ 8 s (in steps, rounded down from seconds), gaps lie in 3–8 s, no start ≥ `steps`, a shove
  may start in the last 6 steps (seed found by search in the test); horizontal force (`force[1] == 0`),
  `|F|·6·dt/M` within 1e-4 of a speed in 0.3–1.5; directions over 2000 shoves have all four quadrants at
  20–30 %. Delay: with `steps` 0 the pushed targets come back at once; with 2, the targets of step n come
  back at step n+2, and steps 0 and 1 return zeros.
- [ ] **Step 2: run**: fails.
- [ ] **Step 3: implement.** Seconds to steps: `start = floor(t / dt)`; direction `φ ∈ [0, 2π)` drawn
  uniform; sines through `libm` (already a workspace dep), so the schedule is the same on every machine.
- [ ] **Step 4: run**: pass.
- [ ] **Step 5: commit** `feat(tasks): randomise body, shoves and control delay`.

---

### Task 3: The observation terms and the layout `standing` v1

**Files:**
- Create: `crates/motion-tasks/src/observe.rs`, `src/standing/layout.rs`, `layouts/standing.v1.json`
- Test: `crates/motion-tasks/tests/tasks/{observe.rs,layout.rs}`

**Interfaces:**
- Produces:
  ```rust
  // observe: body terms, written into a slice, nothing task-specific
  pub struct BodyFrame { … }
  impl BodyFrame {
      pub fn new(body: &Body) -> Result<Self, TaskError>; // pelvis index, joints with parent/child indices
      pub fn gravity(&self, parts: &[PartState], out: &mut [f32]);               // 3
      pub fn pelvis_angular_velocity(&self, parts: &[PartState], out: &mut [f32]); // 3, pelvis frame
      pub fn pelvis_velocity(&self, parts: &[PartState], out: &mut [f32]);         // 3, pelvis frame
      pub fn pelvis_height(&self, parts: &[PartState]) -> f32;                     // above flat ground
      pub fn joint_angles(&self, parts: &[PartState], out: &mut [f32]);   // axis order, P01's joint_angles
      pub fn joint_velocities(&self, parts: &[PartState], out: &mut [f32]); // Decision 3
  }
  // standing::layout
  pub const ACTION_SPAN: f32 = 0.5; pub const LAYOUT_NAME: &str = "standing"; pub const LAYOUT_VERSION: u32 = 1;
  /// The layout of §5.3 for `body`: low/high = ±0.5 cut to each axis's limits.
  pub fn layout(body: &Body) -> Layout;
  ```

- [ ] **Step 1: failing tests**, each `// AC: MP-09.1`: a pelvis tilted 90° about `z` gives gravity
  `[-1, 0, 0]`-like (within 1e-5, sign from the rotation); a pelvis turned by yaw 90° moving with world
  velocity `[1, 0, 0]` gives the velocity in its own frame; height of a pelvis at y 0.93 is 0.93; joint
  velocities: build a `World` of `bodies/human.body.ron`, step it 30 times with random targets
  (seeded), and for every axis the joint velocity at step n is within 0.05 rad/s of
  `(angle(n+1) − angle(n−1)) / (2·dt)`; for a parent and child turning together, 0. Layout: 106
  observation numbers, 32 actions (`body.axis_count()`), term names and units of §5.3, each `low/high`
  inside the axis limits and a knee's low is 0; `check_exported(&layout(&human), Path::new("layouts"))`
  passes.
- [ ] **Step 2: run**: fails.
- [ ] **Step 3: implement**; rotations with `motion_formats::quaternion`; write `layouts/standing.v1.json`
  once with `layout::export` from a small test-only helper run, then commit it.
- [ ] **Step 4: run**: pass.
- [ ] **Step 5: commit** `feat(tasks): observe the body and export the standing layout`.

---

### Task 4: Reward terms and the standing environment

**Files:**
- Create: `crates/motion-tasks/src/standing/{reward.rs,episode.rs}` (and fill `standing.rs`)
- Test: `crates/motion-tasks/tests/tasks/{reward.rs,standing.rs,standing_physics.rs}`

**Interfaces:**
- Consumes: Tasks 1–3; `motion_sim::{World, Controls, NO_HELPER, settings::standard}`,
  `motion_drive::Shoves`, `motion_metrics::fall::FallRule`, `motion_env::{Environment, Outcome, conformance}`.
- Produces:
  ```rust
  // standing::reward — one fn per term, one line in TERMS
  pub struct State<'a> { pub parts: &'a [PartState], pub angles: &'a [f32], pub action: &'a [f32],
                         pub last_action: &'a [f32], pub terminated: bool, pub rest_height: f32, … }
  pub const TERMS: &[(&str, fn(&State<'_>) -> f64)]; // alive, upright, height, still, pose, action_rate, fall
  pub fn weights(w: &Weights) -> [f64; 7]; // in TERMS order
  // standing
  pub enum Ending { Survived, Fell, Broken }
  pub struct EpisodeInfo { pub body: Body, pub scene: Scene, pub delay_steps: u32 }
  pub struct Standing { … }
  impl Standing {
      /// `base` is the body file's body; the factory reads it once.
      pub fn new(settings: Settings, base: Body) -> Result<Self, TaskError>;
      pub fn episode(&self) -> Option<&EpisodeInfo>;  // after reset
      pub fn last_step(&self) -> &Step;               // what the world wrote last
      pub fn ending(&self) -> Option<Ending>;          // after the step that ended the episode
      pub fn start(&self) -> &[PartState];           // the world's start states, for a header
  }
  impl Environment for Standing { … }
  /// The factory the bridge registers: parses the JSON, reads `settings.body` once.
  pub fn factory(config: &str) -> Result<motion_env::Factory, motion_env::EnvError>;
  ```

- [ ] **Step 1: failing reward tests**, each `// AC: MP-09.1`, on hand-built states: upright chest → 0,
  chest tilted 60° → `-(1−0.5)`; pelvis 0.1 m below rest → −0.1; horizontal speed (3, 4) → −25 (vertical
  speed ignored); angles [0.1, −0.2] → −0.05; action change [0.1, 0.1] → −0.02; `fall` −1 only when
  terminated; `alive` 1. `rewards[i] = weight_i × value_i` with the weights of §5.5.
- [ ] **Step 2: failing environment tests**, each `// AC: MP-09.1`: `conformance::check(&factory(json))`
  passes with the settings of `configs/standing.toml` but `episode_seconds = 2`; `reset(seed)` twice gives
  the same `EpisodeInfo` and the same first 100 observations bit for bit, two seeds differ; the scene has
  name `standing`, flat ground with the drawn friction, start `Rest` at (0,0) yaw 0, no clips, no helper,
  `steps` the episode length, `seed` the seed, `body` the settings' path; the built world's ground and parts
  carry that friction (`episode().body` parts and `episode().scene.ground`); the rest pose (output that
  scales to all-zero targets is not needed: send the action 0 rad directly) in a 20 s episode ends
  `Terminated` before step 1200, with a `fall` reward of `-50`; `last_step().helper == NO_HELPER` in every
  step of a 600-step episode with shoves; with delay 2, an action held from step 0 shows up in
  `last_step().targets` from step 2 on, and the first observation's `last_action` is 0 also right after an
  episode that ended with non-zero actions; with `episode_seconds = 0.5` an episode ends `Truncated` at
  step 30 and `ending()` is `Survived`.
- [ ] **Step 3: failing physics tests**, `// AC: MP-09.1`. In `standing_physics.rs`, driving `World`
  directly (the settings refuse friction 0): a body from `randomise::body`, flat ground and every part at
  friction 0, the shoves of `shoves::schedule` turned into pushes with `motion_drive::Shoves`; the body's
  horizontal momentum `Σ mᵢ vᵢ` changes by `M·Δv` over each shove within 5 %. In a `#[cfg(test)]` module of
  `standing.rs`, with a `#[cfg(test)]` field that adds one push to the next step: a push of `1e30` N on the
  pelvis ends `Terminated`, every observation and reward finite, `ending()` `Broken`; a push that carries
  a part beyond 100 m (find the force in the test) also ends `Broken`. The pure judge
  `fn judge(step: &Step, rule: &FallRule) -> Option<Ending>` has unit tests for each case.
- [ ] **Step 4: run**: fails.
- [ ] **Step 5: implement** §5.2 and §5.4 in that order of the step; a new `World` per reset; one `Step`
  buffer reused; observations written in layout order through `BodyFrame`; non-finite numbers replaced by 0
  in the terminating step.
- [ ] **Step 6: run**: pass; also `cargo nextest run -p motion-tasks --release --locked` once to see the
  time of the suite (report it).
- [ ] **Step 7: commit** `feat(tasks): add the standing environment`.

---

### Task 5: The bridge serves `standing`; training through P05 and P06

**Files:**
- Modify: `crates/motion-bridge/Cargo.toml` (`motion-tasks.workspace = true`), `src/tasks.rs`
  (`Task { name: "standing", factory: motion_tasks::standing::factory }`),
  `python/motion_bridge/__init__.py` (`make_task`, in `__all__`), the bridge README
- Create: `tests/tasks/{conftest.py,tasks_support.py,tiny.toml,test_make_task.py,test_training.py}`
- Test: those

**Interfaces:**
- Consumes: Task 4's `factory`.
- Produces:
  ```python
  def make_task(num_envs: int, task: str, settings: Mapping[str, Any], threads: int | None = None) -> BridgeVectorEnv:
      """Write `settings` as JSON (allow_nan=False) and call `make(task, num_envs, text, threads)`."""
  ```
  `tests/tasks/conftest.py`: puts `tests/tasks` and `tests/trainer/support` on `sys.path`; fixture
  `task_repo(tmp_path)` = the trainer's `repo` git checkout plus `bodies/human.body.ron` copied in.

- [ ] **Step 1: failing tests**, `# AC: MP-09.1`: `make_task(4, "standing", settings)` gives a vector env with
  106 observations, 32 actions, the 7 reward terms in order, `physics_json` parsed with
  `rapier_version == "0.36.1"`, `steps_per_second == 60`, `solver_iterations == 8`,
  `internal_pgs_iterations == 2` (the values of `settings::standard()`); an unknown settings
  key raises `ValueError` naming it; `make_task` with `task="nope"` lists `standing`. In
  `test_training.py`: `cli.main([str(tiny)])` in `task_repo` with `tests/tasks/tiny.toml` (8 envs,
  24 steps, 2 iterations, `checkpoint_every = 2`, networks `[16]`, `torch_threads = 1`, settings of §5.6
  with `episode_seconds = 2`) returns 0; the checkpoint folder `000002` has a layout named `standing`
  version 1 and physics equal to the bridge's `physics_json`; every log line has `reward_terms` with the
  7 names.
- [ ] **Step 2: run** `uv run --locked pytest tests/tasks -q`: fails (no `make_task`).
- [ ] **Step 3: implement.** Check how `uv` rebuilds the bridge (cache-keys cover `crates/*/src`); note the
  build profile maturin uses here and report it (§9 wants it optimised).
- [ ] **Step 4: run**: pass; `uv run --locked pytest tests/bridge -q` still passes.
- [ ] **Step 5: commit** `feat(bridge): serve the standing task and add make_task`.

---

### Task 6: The smoke run (MP-09.2)

**Files:**
- Create: `tests/tasks/standing-smoke.toml`, `tests/tasks/test_standing_smoke.py`, `tests/tasks/smoke_limits.py`

**Interfaces:**
- Consumes: Task 5's `task_repo`, `make_task`.
- Produces: `smoke_limits.verdict(log_lines: list[dict]) -> Verdict` with fields
  `iterations_with_return`, `first_return`, `last_return`, `first_length`, `last_length`, and `passed`.

- [ ] **Step 1: failing unit tests** of `verdict` on synthetic log lines (`# AC: MP-09.2`): 25 lines with
  `mean_return` null in the first 3, rising by 3 per line → passes (first 10 vs last 10 of the 22 non-null
  lines); 19 non-null lines → fails; a rise of 49.9 → fails; a rise of 50 with lengths rising 29 → fails.
- [ ] **Step 2: write the smoke test** (`# AC: MP-09.2`) with the limits of §5.8 as module constants
  under a comment that Jann set them: `MAX_SECONDS = 12 * 60`, `MIN_RETURN_RISE = 50.0`,
  `MIN_LENGTH_RISE = 30.0`, `MIN_ITERATIONS = 20`, `WINDOW = 10`. It times the whole test with
  `time.perf_counter()` from its first line, runs `cli.main([smoke_config])` in `task_repo`, checks one
  segment (`checkpoint_every == iterations`, exactly one checkpoint folder), reads `log.jsonl` and asserts
  `verdict(...).passed` and the time, logging the numbers. Config: settings of §5.6 with full ranges and
  20 s episodes, `num_envs = 128`, `steps_per_env = 24`, `hidden = [64, 64]`, `torch_threads = 1`, the PPO
  values of `configs/standing.toml`, `seed = 0`; `iterations` from a local probe (start at 150) — Task 10
  fixes it from the CI probe.
- [ ] **Step 3: run** the unit tests and the smoke test locally with
  `uv run --locked pytest tests/tasks/test_standing_smoke.py -q --log-cli-level=INFO`; record time and numbers.
  If it does not pass, report the numbers and stop (the session decides; no limit is lowered).
- [ ] **Step 4: commit** `test(tasks): smoke run of the standing task`.

---

### Task 7: `motion train <task>`

**Files:**
- Create: `crates/motion-cli/src/commands/train.rs`, `src/commands/train/child.rs`
- Modify: `crates/motion-cli/src/commands.rs` (one variant, one arm), `crates/motion-cli/Cargo.toml`
  (`process-wrap` with `job-object`/`process-group`/`kill-on-drop` features as its docs name them, `ctrlc`;
  dev: `sysinfo`)
- Test: unit tests in `train.rs` and `child.rs`, `crates/motion-cli/tests/train.rs`

**Interfaces:**
- Produces:
  ```rust
  /// One line per task: name and default config.
  pub const TASKS: &[(&str, &str)] = &[("standing", "configs/standing.toml")];
  #[derive(clap::Args)] pub struct Args { task: String, #[arg(long)] config: Option<PathBuf>,
      #[arg(long, conflicts_with = "config")] resume: Option<PathBuf>,
      #[arg(long, requires = "resume")] iterations: Option<u64>, #[arg(long)] cuda: bool }
  const PROGRAM: &str = "uv";
  /// The arguments after `uv`: `run --locked [--no-group cpu --group cuda] motion-train <config>` or
  /// `… motion-train --resume <run> [--iterations N]`.
  fn child_args(args: &Args) -> Result<Vec<OsString>, anyhow::Error>; // unknown task lists TASKS
  // child.rs
  /// Starts `program args` in a job object (Windows) / process group (else), kill on drop; waits,
  /// polling `stop` every 100 ms; on `stop` kills the whole tree and returns `Stopped`.
  pub fn run(program: &OsStr, args: &[OsString], stop: &AtomicBool) -> anyhow::Result<Ended>;
  pub enum Ended { Exited(ExitStatus), Stopped }
  ```

- [ ] **Step 1: failing tests**, `// AC: MP-09.3`: `child_args` for `standing` gives
  `run --locked motion-train configs/standing.toml`; `--config x.toml` replaces it; `--resume runs/a
  --iterations 400` gives `… motion-train --resume runs/a --iterations 400`; `--cuda` inserts
  `--no-group cpu --group cuda` after `--locked`; `motion train walking` (binary test, `CARGO_BIN_EXE_motion`)
  exits 1 and stderr names `standing`; `--iterations` without `--resume` exits 2. Tree test in `child.rs`
  using the test binary as stand-in (`std::env::current_exe()`, env `MOTION_STANDIN=parent|grandchild`
  read by a test function that returns at once without it): the parent starts the grandchild, both write
  their pid into a temp file and sleep 60 s; the test waits for both pids, sets `stop`, `run` returns
  `Stopped`, and within 5 s `sysinfo` finds neither pid. A stand-in that exits 3 gives `Exited` with code 3.
- [ ] **Step 2: run**: fails.
- [ ] **Step 3: implement**; `ctrlc::set_handler` sets the flag (Decision 7); exit codes of Decision 6;
  output inherited; logging says the command it starts.
- [ ] **Step 4: run**: pass, on Windows locally (this machine) and later on CI's Linux.
- [ ] **Step 5: commit** `feat(cli): start the trainer with motion train`.

---

### Task 8: `motion eval <task>`

**Files:**
- Create: `crates/motion-cli/src/commands/eval.rs` (args, run), `src/commands/eval/{run_folder.rs,play.rs,values.rs}`,
  `tests/tasks/make_eval_fixture.py`, `crates/motion-cli/tests/fixtures/standing-run/**` (made by the script;
  its `README.md` says synthetic and how to remake it)
- Modify: `crates/motion-cli/src/commands.rs`, `crates/motion-cli/Cargo.toml` (`motion-tasks`, `motion-policy`,
  `motion-env`, `motion-record`, `rayon`, `toml`, `serde_json`)
- Test: `crates/motion-cli/tests/eval.rs`, unit tests in `run_folder.rs` and `values.rs`

**Interfaces:**
- Consumes: Task 4's `Standing`, `Settings::from_training_config`, `Ending`, `EpisodeInfo`; `motion_policy::{Policy, World}`;
  `motion_env::{episode_seed, scale_action}`; `motion_record::{FileRecorder, Recorder}`; `commands/{outputs,files}.rs`.
- Produces:
  ```rust
  #[derive(clap::Args)] pub struct Args { task: String, #[arg(long)] run: PathBuf,
      #[arg(long)] checkpoint: Option<u64>, #[arg(long, default_value_t = 100)] episodes: u32,
      #[arg(long, default_value_t = 30.0)] seconds: f64, #[arg(long, default_value_t = 9000)] seed: u64,
      #[arg(long)] threads: Option<usize>, #[arg(long)] record: Option<PathBuf>, #[arg(long)] out: PathBuf }
  // run_folder.rs
  pub struct RunFolder { pub settings: Settings, pub checkpoint: (u64, PathBuf), pub training: Training,
                         pub num_envs: u64, pub device: String, pub torch_threads: u64 }
  pub struct Training { pub env_steps: u64, pub steps_per_second: f64, pub collect_steps_per_second: f64 }
  pub fn read(run: &Path, checkpoint: Option<u64>, task: &str) -> anyhow::Result<RunFolder>;
  // play.rs
  pub struct Played { pub seed: u64, pub steps: u32, pub ending: Ending }
  pub fn play_all(policy: &Policy, settings: &Settings, base: &Body, seeds: &[u64], threads: usize,
                  record: Option<&Path>, header: &HeaderParts) -> anyhow::Result<(Vec<Played>, Duration)>;
  // values.rs: the measures of §5.9, names and units exactly as the spec's table, with conditions
  pub fn measures(played: &[Played], …) -> Vec<Measure>;
  ```

- [ ] **Step 1: the fixture.** `make_eval_fixture.py` trains a copy of `tests/tasks/tiny.toml` with
  `iterations = 4`, `checkpoint_every = 2` in a temporary git checkout and copies
  `config.toml`, `run.json`, `log.jsonl` and every `checkpoints/<n>/` (no `tensorboard/`) into the fixture
  folder. Run it; commit with its README.
- [ ] **Step 2: failing unit tests**, `// AC: MP-09.3`: `run_folder::read` on the fixture picks the newest
  checkpoint or the named one, refuses a missing one by name, refuses `task = "other"`; the throughput of
  Decision 9 equals the numbers computed by hand from the fixture's log in the test (sums in the test
  itself), and a log with lines after the checkpoint (copied fixture, appended line) gives the same numbers.
  `values::measures` of 3 survivals, 1 fall, 1 broken gives `episodes 5`, `survived 3`, `falls 1`,
  `broken 1`, `mean_seconds_standing` = mean of steps/60, and the conditions of §5.9.
- [ ] **Step 3: failing binary tests**, `// AC: MP-09.3`, each on a copy of the fixture in a temp dir run from
  the repository root: `motion eval standing --run <copy> --episodes 4 --seconds 2 --out <tmp>/r2.json`
  writes a file `results::load` accepts, `question` R2, 4 seeds equal to `episode_seed(9000, 0, i)`,
  every name of §5.9 with its unit; `--threads 1` and `--threads 4` give equal values except
  `eval_steps_per_second`; a checkpoint whose physics JSON is edited (`internal_pgs_iterations` 1) is
  refused and nothing is written; `--record <dir>` writes 4 episode files that `EpisodeReader` reads, with
  `conditions.control_delay_steps` and the randomised body in the header, and whose step count matches;
  an existing `--out` is left byte for byte and the command fails; `motion eval walking` lists `standing`.
- [ ] **Step 4: run**: fails.
- [ ] **Step 5: implement.** Per episode: `Standing::new(settings with episode_seconds = --seconds, base)`,
  `reset(seed)`, loop `policy.act(obs)` → `scale_action` → `step` until not `Running`. Episodes on a
  `rayon::ThreadPoolBuilder` pool of `--threads` (default `motion_env::default_threads()`), results put back
  in seed order. Recording header: the episode's body and scene, `controller = "policy <run>/<checkpoint>"`,
  `conditions` with `control_delay_steps`, physics, commit, reward terms, `world.start()` (expose it from
  `Standing` as `start()` if Task 4 did not). Values and files through `outputs.rs`/`files.rs` as `sweep` does.
- [ ] **Step 6: run**: pass.
- [ ] **Step 7: commit** `feat(cli): evaluate a trained policy with motion eval`.

---

### Task 9: The built commands end to end

**Files:**
- Create: `tests/tasks/test_commands.py`

- [ ] **Step 1: write the test**, `# AC: MP-09.3`: builds `motion` (Decision 10), copies `bodies/` into
  `task_repo`, writes a tiny config (`tiny.toml` with 2 iterations), runs `motion train standing --config
  tiny.toml` with `cwd=task_repo`, asserts exit 0 and `runs/<name>/checkpoints/000002`, then runs
  `motion eval standing --run runs/<name> --episodes 2 --seconds 1 --out r2.json` and asserts the file loads
  as JSON with `question == "R2"` and `episodes == 2`. `motion train` runs `uv run --locked motion-train`,
  so the test sets `UV_PROJECT` to the real repository root (check this flag in the uv docs with Context7
  first; if uv offers no such way, write the tiny config into the real repository's `runs/`-free temp
  folder and run from the repo root instead, and say so in the report).
- [ ] **Step 2: run** `uv run --locked pytest tests/tasks/test_commands.py -q`: pass; report the time.
- [ ] **Step 3: commit** `test(tasks): run motion train and motion eval end to end`.

---

### Task 10: Probes, the full-run command, status (the session itself, not a subagent)

- [ ] **Step 1:** push the branch, open the PR as draft and watch it (`cargo xtask pr-watch <n>` under Monitor).
- [ ] **Step 2: the CI probe of §5.8.** A temporary commit parametrises the smoke test over seeds 0–7; push,
  read each seed's time, rise of return and of length from the CI log; then revert that commit. Fix
  `iterations` so that every seed passes with margin and the slowest stays below 12 minutes; report the
  spread in the ledger and the PR. If no setting passes, stop and ask Jann (`CLAUDE.md`, "When to stop").
  Reward weights may change here only from what the probe shows, recorded with why.
- [ ] **Step 3:** time a short local run of `configs/standing.toml` (Windows, this machine) and set
  `iterations` of the full run (a multiple of `checkpoint_every`); write the command, expected duration
  and output folder into `docs/status.md` under "Runs for Jann", and the following
  `motion eval standing --run runs/standing --out docs/results/r2.json`.
- [ ] **Step 4:** the final review loop (`CLAUDE.md`), `cargo xtask gate` on Windows,
  `cargo xtask ac-trace --phase P09`, status `pr-open`, the PR ready with the template filled.

---

## Ledger

Rulings, deferred and parked items of the build, in order. Every line goes into the PR.

- Ruling: the build session took over the refinement session's "Active sessions" row — the spec PR #43 is merged and the skill allows it — none.
- Ruling: `process-wrap` and `ctrlc` pins are added in Task 7, where they are used — no unused workspace pins — none.
- Ruling: `motion-env`, `motion-metrics`, `tracing` declared in Task 1 before use — the gate has no unused-dependency check and Task 4 uses them — none.
- Ruling: `Weights::named` repeats field names — a test covers every weight key — a new weight without a line skips its check.
- Ruling: `shove_interval.low` > 0 is guaranteed by the AC limit [3, 8] checked in Task 1 — the schedule needs no own guard — none.
- Ruling: `total_mass` test repeats the sum — kept as a smoke test; the shove-force test uses it — none.
- Ruling: the joint-velocity test compares the backward difference with the mean of the velocities at n and n−1, gravity 0, small targets — Rapier integrates with sub-step means, contacts and limits break the plain central difference; the test still proves frame and sign — a frame error that only shows at large angles would pass.
- Ruling: `BodyFrame` methods index slices of the layout's fixed sizes (a short slice panics) — the environment sizes every buffer from the layout once; clippy's `panic` lint is about the macro — a caller with a wrong buffer panics instead of getting an error.
- Ruling: the non-finite path is proven by `judge` unit tests and the env-level Broken test goes through the 100 m rule — Rapier keeps huge pushes finite for many steps — an env-level NaN path that writes non-finite numbers would only be caught by conformance.
- Ruling: the helper is `NO_HELPER` by construction in the one place controls are built; the test checks every step of a falling episode — the shoves' own physics test covers steps with pushes — a later change that adds a helper only during shoves would pass.
- Ruling: an f32 overflow of a step's numbers with finite states ends `Broken` — the trait promises finite numbers in every step — an episode the fall rule would call standing ends early (has never happened in tests).
- Ruling: `factory_at(config, root)` is public beside `factory` — tests find the body without changing the working folder — one more public item.
- Ruling: the delay-leak test resets after 5 running steps, not after an ended episode — same reset path — none.
- Ruling: P05's test `test_the_shipped_module_has_no_task_yet` became `…_has_only_its_own_tasks` — its premise ended when `standing` shipped; the new one still proves the stand-in is not shipped and the listing is exact — none.
- Ruling: `task_repo` repeats the trainer's ~10-line git isolation — sibling test folders cannot share a fixture without moving P06's — a change of the trainer's isolation does not reach it.
- Ruling: the "no tasks yet" branch of `tasks.rs::find` stays — P05 code the stand-in module shares — unreachable text in the shipped module.
- Ruling: commit trailers name the model that wrote the commit (Sonnet or Opus 5.5) — honest attribution — none.
- Ruling: the plan's passing unit case (slope 3 per line) cannot reach 50 across windows 12 apart; the test uses slope 5 — a plan arithmetic slip — none.
- Ruling: the smoke verdict keeps lines where both mean_return and mean_length are non-null — the trainer computes both over the same ended episodes, so they are null together — a trainer change that logs one without the other would count fewer iterations.
- Ruling: no pass-side boundary tests at exactly 20 lines / +50 / +30 — the `>=` is read in review — a change to `>` would go unnoticed by tests.
- Ruling: `Command::run` returns `anyhow::Result<ExitCode>` — `clippy::exit` is denied and `motion train` must pass the child's code — every command's signature changed by one type.
- Ruling: SIGHUP to the shell can leave a Unix trainer running (only SIGINT is handled) — outside Decision 7, Jann trains on Windows where the job object covers it — a closed Unix terminal can orphan a run.
- Ruling: a failed kill or wait after Ctrl+C exits 1 with the cause named, not 130 — an error path — a script that tests for 130 sees 1 there.
- Ruling: `eval_steps_per_second` counts recording I/O when `--record` is given — "over its wall time" (§5.9); R2's official run is without --record — a recorded run reads slower.
- Ruling: a broken episode is recorded with end reason `Stopped` — the episode contract has only Finished/Fell/Stopped — a replay shows "stopped" for a broken simulation.
- Ruling: the `run` condition is the `--run` text as typed — provenance as given — the same folder typed with backslashes gives another condition value.
- Ruling: `copy_dir` helper exists in unit and integration tests — they cannot share code — none.
- Ruling: the full run is 6000 iterations (147 M steps, ~2.8 h CPU) — standing is easier than the 50–200 M steps of locomotion in the sources, and Jann can resume with --iterations if the curve still rises — a too-short run gives a worse R2 than PPO could reach.
- Ruling: a new reward term touches the function, TERMS, Weights and its arity — a map of weights keyed by TERMS would be one line; P10 adds its own task and terms and can make that change — a second task copies the pattern.
- Ruling: the cold motion-cli build adds ~10 min to CI's python job (30-min limit) — the end-to-end test is what spec §7 asks for; the build shares no cache with the bridge's release build — a slower runner could hit the job timeout.
- Ruling: `motion eval` is written for the one task it plays (concrete `Standing`, standing `Settings`) — one implementation is no basis for an abstraction; P10 generalises eval/{play,run_folder}.rs when it adds imitation — P10 touches more than one line there.
- Ruling: crates/motion-tasks/README.md lists only Task 1's parts — documentation only, no behaviour — a reader of the README misses randomise/shoves/delay/observe/standing until P10 updates it.
- Ruling: the recording's `controller` reads `policy <run>/<checkpoint number>` — cosmetic — it looks like a path but is not one.
- Ruling: the smoke run goes from 400 to 600 iterations — seed 7 cleared the return limit by 1.3 and §5.8 asks for margin; iterations are the build's choice, the limits are not touched — about 1.5 more minutes of CI per code PR.

Measurements and notes:

- Probe CI seeds 1-4 (400 it): return rise 87.4/60.6/75.8/76.8, length rise 89.3/58.9/74.4/78.7, 166-170 s each. Local seed 0: +57.9/+51.9, 153 s.
- Local full config timing (Windows, 1024 envs, 4 torch threads): ~1.65 s/iteration (collect 0.33, learn 1.3), ~15k env steps/s.
- Probe CI seeds 0,5: return rise 77.7/87.1, length 77.0/88.2, 134-136 s.
- Note for Jann (PR): `motion eval` reads the body file from the working folder as spec §5.6/§5.9 say; an edit of bodies/human.body.ron after training changes the evaluation silently unless the axis count changes.
- Probe CI seeds 6,7 (400 it): return rise 66.9/51.3, length 69.9/48.6, 202-207 s.
- 8-seed spread at 400 it (CI): return rise 51.3–87.4 (seeds 0..7: 77.7, 87.4, 60.6, 75.8, 76.8, 87.1, 66.9, 51.3); length rise 48.6–89.3; 134–207 s. Local Windows seed 0: +57.9.
- Probe CI seed 7 at 600 it: return rise 139.1, length rise 147.6, 254 s; committed smoke (seed 0, 600 it) passed in the same run.
