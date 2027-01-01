# P12 Strike Toward a Target Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the human doll walks with its fists in guard and learns with PPO inside Rapier to bring its right
fist to a given point at a given time, 110 to 600 ms ahead; `motion train strike` and `motion eval strike`
give Jann the full run and the numbers of R4.

**Architecture:** a scene's later clip can be held at one pose until a step (scene version 3, its own PR).
What imitation and strike share moves to `motion_tasks::tracking`, whose environment `Tracker<R>` is generic
over the rules of a task; `motion_tasks::strike` adds the schedule of strikes, five observation numbers and
two reward terms. `motion eval strike` plays the policy and P08's doll on the same 100 strikes, and
`motion_metrics::aim` judges them.

**Tech Stack:** Rust 1.99.1, `rapier3d` 0.36.1 through the workspace crates, `rand_chacha`, `serde`, `rayon`,
`clap`; Python 3.14 with the P06 trainer, pytest. No new dependency.

**Spec:** `docs/specs/phases/P12-strike-toward-a-target.md` ("the spec"; §n is its section n) and decision
0018. `docs/contracts/` binds too.

## Files and areas this phase touches

- **Contract PR** (Tasks 1 and 2, branch `docs/scene-hold`, waits for Jann): `docs/contracts/{scene.md,README.md,
  examples/**}`, `crates/motion-formats/**`, `crates/motion-drive/src/{track*,error.rs,sweep/punches.rs}`, and
  `hold: None` wherever a `SceneClip` is built.
- **Phase branch** (Tasks 3 to 11), new: `crates/motion-tasks/src/{tracking*,strike*}`,
  `crates/motion-metrics/src/aim.rs`, `crates/motion-cli/src/commands/eval/{play.rs,tracked.rs,strike*}`,
  `configs/strike.toml`, `layouts/strike.v1.json`, `tests/tasks/{strike-tiny.toml,test_strike_training.py,
  make_strike_fixture.py}`, `crates/motion-cli/tests/{eval_strike*,fixtures/strike-run}`; changed:
  `crates/motion-tasks/src/imitation*` (moves only), `eval*`, `train.rs`, `crates/motion-bridge/src/tasks.rs`,
  `crates/motion-drive/tests/drive/synthetic.rs` and the example `synthetic_clips`, READMEs, `docs/status.md`.
- After P11's build is merged (Task 11): the entries of R4 in `crates/motion-compare`, `--r4` of `motion compare`.
- Not touched while P11 is active: `crates/motion-compare`, `compare*`, `replay.rs` and `outputs.rs` in
  `crates/motion-cli/src/commands`, `crates/motion-viewer`.
- Protected, and not changed on the phase branch: `docs/**` outside plans/status/results,
  `crates/motion-formats/**`, `.github/**`, `xtask/**`, `gate/**`, `[workspace.lints]`, `[tool.ruff]`.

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

**MP-12 Strike**
- MP-12.1 A task whose inputs include the target position and the seconds until the strike is due,
  varied 110–600 ms, with reward for fist position and speed near the due time only.
- MP-12.2 `motion train strike` and `motion eval strike` write the measures of R4.

**Rules for every task**

- Tests first (superpowers:test-driven-development). A Rust test that proves an AC has `// AC: MP-12.n`
  directly above `#[test]`; a Python test `# AC: MP-12.n` directly above `def test_…`. Never remove, weaken,
  edit or retag an existing test; P10's tests pass as they are.
- Library code: no `unwrap`, `expect`, `panic`, `print`, `allow`; every public item documented; clippy
  pedantic is an error; `#[expect(…, reason = "…")]` only with a real reason. Files below 400 lines,
  functions below 50. Errors are typed and name the key, file or part; `anyhow` only in `motion-cli`.
- A shared part knows nothing of a task; a task is one module plus one line in each registry.
- Physics tests use tolerances; determinism tests compare bits. Tests need no fetched clips and say that
  their clips are synthetic. A test with real clips is `#[ignore = "needs data"]` and reads `MOTION_DATA`
  or `data/`.
- Paths through `std::path`/`pathlib`; LF in files we write.
- No number, weight or setting is changed to make a result look better (hard rule 8). Nothing is ever tuned
  on the 100 strikes of §5.8.
- Commits: Conventional Commits, scopes `contracts`, `tasks`, `metrics`, `bridge`, `cli`; subject at most 72
  characters, imperative, lower case; footers `Refs: MP-12.n`, `Phase: P12`,
  `Co-Authored-By: Claude Code <noreply@anthropic.com>`.
- Before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo nextest run -p <crates touched> --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`;
  for Python `uv run --locked ruff format --check`, `uv run --locked ruff check`,
  `uv run --locked pytest <files touched>`. Subagents never push and never dispatch subagents.

## Review Focus

Inputs the spec implies that are easy to miss; each has a test in the task named.

- `from` equal to `at` with `until_step` equal to `start_step` (no hold at all), and a hold the clip reaches only
  after `until_step`: the poses equal those of the same clip without `hold`, in bits (Task 2).
- An episode too short for one strike, and one whose guard layer after the last strike would start past the end:
  it plays, never tells, and pays no strike reward (Task 5).
- A pelvis turned by 1.1 rad: `strike_target` is in its frame, and the target comes from the track, so a doll
  that lags does not move it (Task 5).
- A fall in step `d` itself: not on target and not on time, while its peak still counts in the spread (Task 7).
- A run whose settings narrow `notice_steps` or `box`: the 100 strikes of the evaluation stay those of the
  constants (Task 6).

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. **The code of the hold is in the contract PR.** Else a merged `main` would read a `hold` and ignore it.
2. **A scene that says version 2 but has a `hold` is read.** The version is a marker without a value in the
   types; the key means the same in both. The page says so.
3. **A sweep refuses a punch clip with a `hold`** (`DriveError::PunchHold`): it moves the start of that clip,
   which would leave `until_step` behind.
4. **`Tracker<R: Rules>` is the environment of both tasks,** `Imitation` its alias. The 183 observation
   numbers and 14 reward terms are written by `tracking`; a task appends its own.
5. **`pause_steps`** must lie within 63 to 150: after 48 + 15 steps the next guard has its full weight.
6. **A strike fits** when `due + 30 < steps`, so 30 whole steps follow the due one. The evaluation's episodes have
   `due + 31` steps. When a strike does not fit, no further one is drawn.
7. **The guard after the last strike** is held `until_step: steps + 2`, as is the first layer without any strike: with
   `steps` the last observations would show the reference move (found in the review of Task 5).
8. **The wanted speed** of `strike_speed` is that of the reference's fist relative to its pelvis at the end of
   step `d`, computed per strike.
9. **0.2 m is compared in single precision,** as positions are recorded: exactly 0.2 m counts.
10. **Aim values:** a broken episode has no strike report (P07), so its strike is never on time and gives no
    peak; its distance counts if it broke after step `d`. `strikes_past_target` looks at the measured steps of
    the attempt, also before a fall. `strikes_due` is given for all strikes and per band. `peak_delay_spread`
    is the sample standard deviation, as P07's spread. A mean over nothing is left out.
11. **The 100 strikes** use constants for notice, pause and box, seed 12000, and the run's `part`, frames, clips
    and body.
12. **A third synthetic clip,** `clips/guard_punch.clip.json`, stands still in guard until frame 32 and peaks at
    frame 37; the two others do not change, so their hashes stay.
13. **Tuning rule, fixed before any probe:** the committed values are the spec's. They change only if, in the
    smoke run, the mean of a strike term per rewarded step ends below that of a policy that always gives 0. Then
    only the weights of the two strike terms change, by one factor for both, 2 or 4.

---

## Part A: the contract PR (branch `docs/scene-hold`)

### Task 1: Scene version 3 with `hold`

**Files:**
- Modify: `crates/motion-formats/src/{envelope.rs,scene.rs,scene/validate.rs}`, `docs/contracts/{scene.md,README.md}`,
  `docs/contracts/examples/{bumps.scene.ron,fall.episode.msgpack}`, every file that builds a `SceneClip`
- Test: `crates/motion-formats/tests/formats/{scene.rs,episode.rs,examples.rs,pages.rs}`; fixtures
  `crates/motion-formats/tests/fixtures/{bumps-v2.scene.ron,fall-scene-v2.episode.msgpack}` (today's two examples,
  copied byte for byte before anything changes, with a README that says they are synthetic and why they stay)

**Interfaces:**
- Produces:
  ```rust
  pub trait Format { …; /// The oldest version still read; a format that does not say so reads only its own.
      const OLDEST: u32 = Self::VERSION; }
  impl Format for Scene { const VERSION: u32 = 3; const OLDEST: u32 = 2; … }
  pub struct SceneClip { …, #[serde(default, skip_serializing_if = "Option::is_none")] pub hold: Option<Hold> }
  /// A clip that stands still at a time of its own until a step.
  #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)] #[serde(deny_unknown_fields)]
  pub struct Hold { pub at: f32, pub until_step: u32 }
  ```

- [ ] **Step 1: failing tests.** A scene with `hold: (at: 0.5333, until_step: 120)` on its second clip loads, saves
  as `version: 3` and loads equal. `bumps-v2.scene.ron` loads and is saved as version 3 with everything else equal;
  the episode fixture is read, its scene as it was written. Versions 1 and 4 are refused, alone and
  in an episode, and the text names the versions read. Refused with the key: `hold` on `clips[0]`
  (`clips[0].hold`), `at` below `from` or below 0 without `from`, NaN and infinite `at` (`clips[1].hold.at`),
  `until_step` before `start_step` (`clips[1].hold.until_step`), an unknown key in the hold. `until_step` beyond
  the scene's `steps` is accepted. Every other format still refuses each version but its own.
- [ ] **Step 2: run** `cargo nextest run -p motion-formats --locked`: the new tests fail.
- [ ] **Step 3: implement.** `FormatVersion` and `Envelope::check` accept `OLDEST..=VERSION`; writing gives
  `VERSION`. Existing tests that name the version of a scene in an expected text or a built scene change only in
  that number. The ten files of `scenes/` stay byte for byte.
- [ ] **Step 4: page and example.** `scene.md`: version 3 and what it brings, both versions read, the key table
  with `hold?`, `at`, `until_step`, the rules of §6 in "A clip over another", the rejections, plan decision 2.
  `README.md`: the second exception to "one version per format" and the versions list. `bumps.scene.ron` gets a
  hold on its second clip; the example episode is written anew by the way its test or example makes it.
- [ ] **Step 5: run** `cargo nextest run --workspace --locked`. **Step 6: commit**
  `feat(contracts)!: let a clip of a scene be held in scene version 3`, with
  `BREAKING CHANGE: scenes are written as version 3; version 2 is still read`.

---

### Task 2: The track holds a clip

**Files:**
- Modify: `crates/motion-drive/src/{track/layer.rs,error.rs,sweep/punches.rs}`, `crates/motion-drive/README.md` if it names the rules
- Test: `crates/motion-drive/tests/drive/{holds.rs (new),main.rs}`

**Interfaces:**
- Consumes: `motion_formats::scene::Hold`.
- Produces: `DriveError::HoldPastEnd { file: String, at: f64, duration: f64 }`, `DriveError::PunchHold { scene: String }`;
  `LayerTimes` as before, `end` with the hold in it.

The time in the clip, `e` s after its start, with `reach = at - from` and `held = max(0, until - start - reach)`:
`from + e` while `e < reach`; `at` while `e < reach + held`; else `from + e - held`. With `held` 0 the first formula
always holds, unchanged in bits. The clip plays `duration - from + held` seconds; weight, `SHORTEST` and the end
use that length.

- [ ] **Step 1: failing tests** on the synthetic walk and punch: the pose before the hold equals the clip without
  hold, in bits; at three times in the hold the free joints equal the clip at `at`, in bits, with velocities below
  1e-9; `s` seconds after `until_step` pose and velocities equal those of the clip alone at `at + s`; a hold from
  the first step (`from = at`); the blend rises over the first 0.25 s of episode time during a hold; a hold past the
  scene's end; `held` 0 in both forms of the Review Focus, in bits against no `hold`; a clip with 0.4 s left plus a
  hold of 0.2 s is accepted, without it `LayerShort`; `at` past the end is `HoldPastEnd`; a sweep whose punch clip has a
  hold is `PunchHold`; a later layer over a held one; the chest under a turning base follows the aim rule in a hold;
  a two-clip scene without `hold` keeps the poses it has today, compared in bits with numbers stored before the change.
- [ ] **Step 2: run**: fails. **Step 3: implement.** **Step 4:** `cargo nextest run -p motion-drive -p motion-tasks -p motion-cli --locked` passes.
- [ ] **Step 5: commit** `feat(contracts): hold a later clip until a step`.

**Then (controller):** review of both tasks, whole-branch review of the contract branch, gate, PR
`feat(contracts)!: hold a clip in scene version 3 (docs)`, message to P11's session, merge of `docs/scene-hold`
into `phase/P12-strike`.

---

## Part B: the phase branch

### Task 3: `tracking`, what imitation and strike share

**Files:**
- Create: `crates/motion-tasks/src/tracking.rs`, `src/tracking/{correction,reference,lost,observe,layout,reward,reward/tracking,
  reward/costs,settings,files,episode,environment}.rs`
- Modify: `crates/motion-tasks/src/{lib.rs,imitation.rs,imitation/*.rs}`, `crates/motion-tasks/README.md`
- Test: none changes; unit tests move only with code that is not public

**Interfaces:**
- Produces, in `motion_tasks::tracking`:
  ```rust
  pub enum Ending { Survived, Fell, Broken, Lost }
  /// What every environment of a task shares.
  pub struct Shared { pub name: &'static str, pub body: Body, pub layout: Layout, pub terms: Vec<String>,
      pub weights: Weighted, pub physics: PhysicsSettings, pub helper: HelperSettings /* full */, pub lost: LostLimits }
  /// One episode as a seed gives it.
  pub struct Drawn<P> { pub stage: Stage, pub delay_steps: u32, pub plan: P }
  /// What a task adds to following clips.
  pub trait Rules: Send + Sync + 'static {
      /// What an episode asks besides its stage, and the same once the track is known.
      type Plan: Send; type Goal: Send;
      fn shared(&self) -> &Shared;
      fn draw(&self, seed: u64) -> Result<Drawn<Self::Plan>, TaskError>;
      fn goal(&self, plan: Self::Plan, driver: &Driver, body: &Body) -> Result<Self::Goal, TaskError>;
      /// Writes the numbers after the 183 shared ones; `next` is the step to come.
      fn observe(&self, goal: &Self::Goal, parts: &[PartState], next: u32, out: &mut [f32]);
      /// Writes the weighted terms after the 14 shared ones, for the step that just ended.
      fn reward(&self, goal: &Self::Goal, now: &Step, out: &mut [f32]);
  }
  pub struct Tracker<R: Rules> { … } // the environment; every method `Imitation` has today, and:
  impl<R: Rules> Tracker<R> {
      pub fn new(task: Arc<R>) -> Result<Self, TaskError>;
      pub fn reset_to_plan(&mut self, stage: Stage, plan: R::Plan, observation: &mut [f32]) -> Result<(), EnvError>;
      pub fn goal(&self) -> Option<&R::Goal>;
  }
  impl<R: Rules<Plan = ()>> Tracker<R> { pub fn reset_to(&mut self, stage: Stage, observation: &mut [f32]) -> Result<(), EnvError>; }
  pub type Imitation = Tracker<imitation::Task>; // in `imitation`; its Plan and Goal are ()
  // layout.rs: the shared parts of both layouts
  pub const CORRECTION_SPAN: f32 = 0.5; pub fn observations(body: &Body) -> Vec<Observation>; pub fn corrections(body: &Body) -> Action;
  // settings.rs: LostLimits, TermSettings, and the checks both settings use: hash, number, helper, ground, path, and
  pub fn scaled(full: &HelperSettings, factor: f64) -> Option<HelperSettings>; // None at factor 0
  pub fn read_request<S: DeserializeOwned>(text: &str, levels: impl Fn(&S) -> usize) -> Result<(S, usize), TaskError>;
  // files.rs: the body and clips of a run, each held to its hash; a wrong hash names the key of the setting
  pub fn load(body: (&str, &str), data: &str, clips: &[(&str /* key */, &str /* file */, &str /* sha256 */)], root: &Path)
      -> Result<(Body, Vec<LoadedClip>), TaskError>;
  ```
  Every path P10's tests use (`imitation::{reward,observe,lost,reference,layout,settings,levels,files}::…`, the private
  `imitation::episode::EndRules`, the test-only `extra_push`) stays valid through re-exports.

- [ ] **Step 1:** `cargo nextest run -p motion-tasks -p motion-cli --locked`; note the counts in the report.
- [ ] **Step 2: move** in small commits that each pass: the leaf modules; layout, settings and files; then the
  environment behind `Tracker<R>`. The order of the draws, reward terms and arithmetic does not change.
- [ ] **Step 3: run** the command of Step 1: same counts, every test untouched (`git diff --stat` shows no file
  under `tests/` and not `imitation/tests.rs`); `layouts/imitation.v1.json` unchanged; `uv run --locked pytest tests/tasks` passes.
- [ ] **Step 4: commits** `refactor(tasks): …`, `Refs: MP-12.1`.

**Then (controller):** `motion eval imitation` on `runs/imitation` before and after gives the values of
`docs/results/r3.json` in bits (§5.1).

---

### Task 4: Settings, files and the synthetic guard punch

**Files:**
- Create: `crates/motion-tasks/src/strike.rs`, `src/strike/settings.rs`, `configs/strike.toml`,
  `crates/motion-cli/tests/fixtures/imitation-data/clips/guard_punch.clip.json`
- Modify: `crates/motion-tasks/src/lib.rs`, `crates/motion-drive/tests/drive/{synthetic.rs,fixture_clips.rs}`,
  `crates/motion-drive/examples/synthetic_clips.rs`, the README of `imitation-data`
- Test: `crates/motion-tasks/tests/tasks/{strike_settings.rs,main.rs}`

**Interfaces:**
- Consumes: `tracking::{settings,files}`.
- Produces:
  ```rust
  pub struct Settings { body, body_sha256, data, clip, clip_sha256, punch, punch_sha256: String, episode_seconds,
      ground_size: f64, friction, mass_scale, motor_scale: Range, delay_steps: StepRange, lost: LostLimits,
      helper: HelperSettings, reward: BTreeMap<String, TermSettings>, strike: StrikeSettings, levels: Vec<Level> }
  pub struct StrikeSettings { pub part: String, pub hold_frame: u32, pub peak_frame: u32, pub notice_steps: StepRange,
      pub pause_steps: StepRange, pub r#box: [f64; 3] }
  pub struct Level { pub helper_factor: f64 }
  impl Settings { pub fn from_json; pub fn from_training_config; pub fn check; pub fn episode_steps; }
  pub struct Request { pub settings: Settings, pub level: usize } // from_json
  pub struct Files { pub body: Body, pub walk: LoadedClip, pub punch: LoadedClip } // load(&Settings, root)
  pub const NOTICE: StepRange = StepRange::new(7, 36); pub const PAUSE: StepRange = StepRange::new(75, 150);
  pub const BOX: [f64; 3] = [0.30, 0.25, 0.15]; // x sideways, y height, z along the walk
  // synthetic.rs
  pub fn guard_punch(body: &Body) -> Clip; // not cyclic, 2.4 s, title "synthetic"
  ```
  `guard_punch`: still from frame 0 to 32 with the elbow bent, the right arm extends from frame 32 to 42 by
  `smooth`, so the hand is fastest at frame 37 at 5 to 9 m/s relative to the pelvis; it returns between 1.0 and 1.5 s.

- [ ] **Step 1: failing tests**, each `// AC: MP-12.1`: `configs/strike.toml` has the values of §5.5 and §5.6, equal to
  `configs/imitation.toml` in every shared key (compared in code, helper, lost and the 14 terms included), the two
  hashes of `data/LICENSES.md`, factors 1, 0.6, 0.3, 0.2, and reads the same as TOML and JSON. Refused by name: an
  unknown and a missing key at each depth, `shove_interval`, `levels[0].ground_height`, `notice_steps` `[6, 36]` and
  `[7, 37]`, `pause_steps` `[62, 150]`, a box side above that of §5.4, negative or NaN, `peak_frame` not above
  `hold_frame`, a missing or extra reward term, a `sigma` missing on `strike_position`, factors that rise, do not
  start at 1 or leave 0 to 1, a wrong `curriculum`. Files: a changed punch names `punch_sha256`; a cyclic punch, a punch
  without 0.5 s after `hold_frame`, a walk that is not cyclic, and a `part` that is no `Striker` are refused.
  The detector (`motion_metrics::report`) finds the peak of `guard_punch`, played kinematically over the walk, in the
  step that ends at frame 37 of the clip; the same for the real clip in an `#[ignore = "needs data"]` test.
- [ ] **Step 2: run**: fails. **Step 3: implement**; the file fixture is written by the example, the two old
  files unchanged in bytes. `configs/strike.toml`: `name = "strike"`, `[curriculum] levels = 4, success = 0.9`,
  `strike_position` weight 20 σ 0.2, `strike_speed` weight 10 σ 1.5, `iterations = 800` with a comment that Task 10 sets it.
- [ ] **Step 4: run**: pass. **Step 5: commit** `feat(tasks): read the settings of the strike task`.

---

### Task 5: The strike environment

**Files:**
- Create: `crates/motion-tasks/src/strike/{schedule,episode,layout,observe,reward}.rs`, `layouts/strike.v1.json`
- Modify: `crates/motion-tasks/src/strike.rs`, `crates/motion-bridge/src/tasks.rs`, `crates/motion-tasks/README.md`
- Test: `crates/motion-tasks/tests/tasks/strike_{schedule,layout,observe,reward,episode,leak}.rs`

**Interfaces:**
- Consumes: Tasks 2 to 4.
- Produces:
  ```rust
  /// A strike as it is drawn. It is due at the end of step `due` and told `notice` steps before.
  pub struct Planned { pub due: u32, pub notice: u32, pub offset: [f64; 3] }
  impl Planned { pub fn told_from(&self) -> u32; /* due + 1 - notice */ }
  /// A strike with its target in the world and the fist speed the clip has at its peak.
  pub struct Strike { pub planned: Planned, pub target: [f32; 3], pub speed: f64 }
  pub const RECOVERY_STEPS: u32 = 48; pub const AFTER_STEPS: u32 = 30;
  pub struct Draws { pub pause: StepRange, pub notice: StepRange, pub r#box: [f64; 3] }
  pub fn draw(draws: &Draws, steps: u32, rng: &mut ChaCha8Rng) -> Vec<Planned>;       // per strike: pause, notice, x, y, z
  pub fn layers(strikes: &[Planned], punch: &Punch<'_>, steps: u32) -> Vec<SceneClip>; // file, hold and peak frame
  pub fn placed(planned: &[Planned], driver: &Driver, body: &Body, part: usize) -> Result<Vec<Strike>, TaskError>;
  pub struct Task { … } impl Task { pub fn new(settings, level, files) -> Result<Self, TaskError>;
      pub fn helper(&self) -> Option<HelperSettings>; } impl Rules for Task { type Plan = Vec<Planned>; type Goal = Vec<Strike>; }
  pub type StrikeEnv = Tracker<Task>; pub fn factory(config: &str) -> Result<Factory, EnvError>; pub fn factory_at(…);
  pub fn layout(body: &Body) -> Layout; // "strike" version 1, 188 numbers
  ```
  Of several strikes at most one is told at a time, since a pause is at least 63 steps.

- [ ] **Step 1: failing tests of the schedule**, `// AC: MP-12.1`: over 2000 seeds of 1200 steps every notice from 7 to
  36 occurs and none else, first notices lie in 75..=150, each later one 75..=150 after the due step before it,
  `due + 30 < steps`, offsets lie in the box and come within 2 % of each side; 20 s give 7 to 10 strikes on average.
  Layers for dues 100 and 250 of 400 steps: starts 0, 148, 298; `until_step` 96, 246, 402; `from == at == 32/60`. With a
  last due step of 360 there is no layer after it. No strike: one guard held to the end. The peak of the
  reference, by the detector, is in the due step for 20 seeds.
- [ ] **Step 2: failing tests of layout and observation**, `// AC: MP-12.1`: the first 183 numbers are those of layout
  `imitation` (terms compared), then `strike_told` 1, `strike_seconds` 1 s, `strike_target` 3 m; `check_exported`. For
  due 100 and notice 7: before step 93 all five are 0; before 94 told 1 and seconds 7/60; before 101 told 1 and
  0 s with the target; before 102 all 0. Same for notice 36. A pelvis turned by 1.1 rad sees the target in its frame; turning and moving
  doll, clip and target together changes nothing within 1e-4; a doll moved alone changes `strike_target` and not the goal.
- [ ] **Step 3: failing tests of the reward**, `// AC: MP-12.1`: 16 terms, P10's 14 first in their order. At steps `d - 1`,
  `d`, `d + 1` a fist on the target gives 20, one 0.2 m off 20·e⁻¹; the clip's speed gives 10, 1.5 m/s off 10·e⁻¹; at
  `d - 2`, `d + 2` and without a strike both are exactly 0.0, on the target or not.
- [ ] **Step 4: failing tests of the episode**, `// AC: MP-12.1`: `motion_env::conformance::check` at every level; the
  helper of level k; the draw order body, delay, time in the walk, strikes; flat ground, no shoves; a correction of 0 with the plain
  body and full helper gives `motion_drive::episode::run` on the same scene in bits over at least two strikes; lost,
  fall and length end an episode and a missed strike does not; an episode too short for a strike plays with all strike numbers 0.
- [ ] **Step 5: failing test of the leak** (`strike_leak.rs`), `// AC: MP-12.1`: two episodes from equal stages whose first strike
  is due 40 steps apart, played with the same actions: every observation and reward before the earlier notice is equal in bits;
  the same for the second strike after an equal first one; and the first differing clip number comes no earlier
  than one observation after the notice, at notice 7.
- [ ] **Step 6: run**: fails. **Step 7: implement**, register `strike` in the bridge, export the layout once.
- [ ] **Step 8: run**: pass. **Step 9: commits** `feat(tasks): draw the strikes of an episode`,
  `feat(tasks): train strikes toward a target`.

---

### Task 6: The 100 strikes of R4

**Files:**
- Create: `crates/motion-tasks/src/strike/generated.rs`
- Test: `crates/motion-tasks/tests/tasks/strike_generated.rs`

**Interfaces:**
- Produces:
  ```rust
  pub const GENERATED: u32 = 100; pub const GENERATED_SEED: u64 = 12000;
  pub struct Generated { pub stage: Stage /* without a helper */, pub planned: Planned }
  pub fn generated(settings: &Settings, files: &Files, steps_per_second: u32) -> Result<Vec<Generated>, TaskError>;
  ```
  Scene `strike-001` … `strike-100`, seed `episode_seed(GENERATED_SEED, 0, number)`; draws: the time in the walk,
  then notice step, notice and offset as in training from `PAUSE`, `NOTICE`, `BOX`; plain body, flat ground with friction
  0.8, `steps = due + 31`, the punch layer alone (its next guard would start after the end).

- [ ] **Step 1: failing tests**, `// AC: MP-12.2`: two calls are equal; all 100 differ in due step or target; every scene validates
  and starts through `reset_to_plan`; notices lie in 7..=36 with all three bands of §5.8 taken; `steps == due + 31`;
  `notice_steps = [36, 36]` and a smaller box in the settings change nothing.
- [ ] **Step 2: run**: fails. **Step 3: implement.** **Step 4: run**: pass. **Step 5: commit** `feat(tasks): fix the strikes that judge r4`.

---

### Task 7: `motion_metrics::aim`

**Files:**
- Create: `crates/motion-metrics/src/aim.rs`; Modify: `crates/motion-metrics/{src/lib.rs,README.md}`
- Test: `crates/motion-metrics/tests/metrics/aim.rs`

**Interfaces:**
- Produces:
  ```rust
  /// What a strike was asked to do.
  pub struct Aim { pub part: String, pub due_step: u32, pub notice_steps: u32, pub target: [f32; 3] }
  impl Aim { pub fn attempt(&self) -> Attempt; } // due + 1 - notice ..= due + 15
  /// How a strike did; none where the episode has no such number.
  pub struct Aimed { pub notice_steps: u32, pub distance: Option<f64>, pub closest: Option<f64>, pub peak_delay_steps: Option<i64>,
      pub reached_due: bool }
  impl Aimed { pub fn of(episode: &Episode, aim: &Aim) -> Result<Self, MetricsError>; pub fn on_target(&self) -> bool;
      pub fn on_time(&self) -> bool; pub fn past_target(&self) -> bool; }
  pub fn aim_measures(aimed: &[Aimed], steps_per_second: u32, conditions: &Conditions) -> Vec<Measure>;
  pub fn aim_counts(aimed: &[Aimed], conditions: &Conditions) -> Vec<Measure>; // due, on target, on time
  ```
  Names and units as in §5.8: `strikes_due`, `strikes_on_target`, `strikes_on_time`, `strikes_past_target` (count),
  `target_distance` (cm), `peak_delay`, `peak_delay_spread` (ms). Plan decisions 9 and 10 bind.

- [ ] **Step 1: failing tests** on synthetic episodes, `// AC: MP-12.2`: exactly 0.2 m is on target and the next `f32` above is not;
  peaks 1 step early and late are on time, 2 are not, on both sides; a peak outside the attempt does not count; a fall
  in `d - 1` and in `d` is neither on target nor on time, a fall in `d + 1` can be both; the peak before such a fall is still in
  P07's spread; no strike found: not on time, no delay; a broken episode, before and after `d`; an episode that ends before
  `d`; an unknown part and a part that is no striker are `MetricsError`s. Values of 4 strikes by hand: counts out of 4 and not out of those
  found, mean distance over those that got there, mean and sample spread of the delay in ms; nothing for a mean of none.
- [ ] **Step 2: run**: fails. **Step 3: implement** with the crate's detector and `Measured`. **Step 4: run**: pass.
- [ ] **Step 5: commit** `feat(metrics): judge a strike against its target`.

---

### Task 8: One play loop for `motion eval`

**Files:**
- Create: `crates/motion-cli/src/commands/eval/{play.rs,tracked.rs}`
- Modify: `eval.rs`, `eval/{standing/play.rs,imitation.rs,imitation/{play,values}.rs}`
- Test: existing tests untouched

**Interfaces:**
- Produces:
  ```rust
  // eval/play.rs
  pub trait Recorded: Environment { fn last_step(&self) -> &Step; } // Standing, Tracker<R>
  /// Drives `env` with `policy` until its episode ends; `each` gets every step.
  pub fn drive<E: Recorded>(policy: &Policy, env: &mut E, observation: &mut [f32], each: impl FnMut(&Step) -> anyhow::Result<()>) -> anyhow::Result<u32>;
  pub struct HeaderParts { pub controller: String, pub commit: String }
  // eval/tracked.rs: what the evaluations of clip-following tasks share
  pub struct Chosen<S> { pub folder: RunFolder<S>, pub segment: Segment, pub rule: Rule }
  impl<S> Chosen<S> { pub fn of(run: &Path, task: &str, checkpoint: Option<u64>, settings: impl Fn(&str) -> Result<S, TaskError>) -> anyhow::Result<Self>; }
  pub fn best_of_r1(path: &Path, physics: &PhysicsSettings) -> anyhow::Result<(Plan, BestOfResults)>;
  pub fn policy_episode<R: Rules>(…) -> anyhow::Result<(Episode, Option<Reference>)>; // records when given a path
  pub fn end_reason(ending: Option<Ending>) -> anyhow::Result<EndReason>;
  pub fn checkpoint_values<S>(…) -> Vec<Measure>; // level, helper_factor, level_passed, training values
  ```

- [ ] **Step 1:** note the counts of `cargo nextest run -p motion-cli --locked`. **Step 2: refactor**; order and bits of the values stay.
- [ ] **Step 3: run**: same counts, tests untouched. **Step 4: commit** `refactor(cli): play every task with one loop`.

---

### Task 9: `motion train strike` and `motion eval strike`

**Files:**
- Create: `crates/motion-cli/src/commands/eval/strike.rs`, `eval/strike/{play,values}.rs`, `tests/tasks/{strike-tiny.toml,
  make_strike_fixture.py,test_strike_training.py}`, `crates/motion-cli/tests/fixtures/strike-run/**`
- Modify: `eval.rs` (subcommand and `TASKS`), `train.rs` (one line), `tests/tasks/tasks_support.py`, `crates/motion-cli/README.md`
- Test: `crates/motion-cli/tests/eval_strike.rs`, unit tests in the new files

**Interfaces:**
- Consumes: Tasks 5 to 8.
- Produces: the command of §5.8 with `--run`, `--checkpoint`, `--r1`, `--threads`, `--record`, `--out`; no option for number or seed.
  Controllers `policy` and `no_learning`.

- [ ] **Step 1: failing Python tests**: `# AC: MP-12.1` `make_task(4, "strike", …, level=1, levels=2)` has 188 observations, 32
  actions, 16 terms; `strike-tiny.toml` (episodes of 4 s, `pause_steps = [63, 70]`, `guard_punch`, 2 levels, `success = 0.0`,
  8 environments, two segments of 2 iterations of 60 steps) trains, its checkpoints have levels 1 and 2 passed, and the log
  has a `strike_position` above 0. `# AC: MP-12.2` `motion train strike` names `configs/strike.toml` (Rust test beside those of `train.rs`).
- [ ] **Step 2:** the fixture script, like `make_imitation_fixture.py`, writes `strike-run`.
- [ ] **Step 3: failing Rust tests**, `// AC: MP-12.2`: the command writes a file `results::load` accepts, question R4, with every value
  of §5.8 for both controllers, `strikes_due` 100 and three bands that add up to it, `attempts` 100, and the checkpoint values; one and four threads
  give equal files but for `command`; `--record` writes `strike-001` … `-100` whose headers hold `strike_due_step`,
  `strike_notice_step`, `strike_target_x`, `_y`, `_z`, `level`, `helper_factor`, and from which `Aimed::of` gives the distances and
  delays of the file again; both controllers get equal stages but for the helper, and equal targets; the choice of checkpoint and its
  warning as in P10; nothing is written when `--out` or a recording exists, a hash differs, or `r1.json` has no usable setting.
- [ ] **Step 4: implement.** Totals through `Totals::of` with `StrikeMode::Attempts`; `no_learning` through `episode::run`
  with the best setting put on the run's helper. `strike_notice_step` is `due + 1 - k`.
- [ ] **Step 5: run**: pass; report the time of the 200 episodes in a debug build. **Step 6: commits**
  `feat(cli): train the strike task`, `feat(cli): evaluate the strike task`.

---

### Task 10: The smoke run and the run for Jann (controller)

**Files:** Modify: `configs/strike.toml`, `docs/status.md`, `crates/motion-tasks/README.md`

- [ ] **Step 1:** `cargo nextest run --workspace --locked --run-ignored only` for this phase's tests that need data.
- [ ] **Step 2:** a smoke run of `configs/strike.toml` of at most 15 minutes on Windows; read return, episode length, level, both strike terms
  and steps per second, and compare the strike terms with a policy that gives 0. Plan decision 13 rules any change.
- [ ] **Step 3:** `motion eval strike` on it into the scratch folder, as a check of the command.
- [ ] **Step 4:** `iterations` = the multiple of 200 nearest to 10 hours at the measured speed, with the speed in a comment.
- [ ] **Step 5:** "Runs for Jann": both commands, time, run folder, the `--resume` line. **Step 6: commit** `feat(tasks): set the full run of strike`.

---

### Task 11: R4 in `motion compare` (only once P11's build is on `main`)

**Files:** `crates/motion-compare` (R4's entries in `measures`), `crates/motion-cli/src/commands/compare*` (`--r4`), their tests

- [ ] **Step 1:** merge `origin/main`; read how P11 registers a measure and a results file; write the interface found into this task.
- [ ] **Step 2: failing tests**, `// AC: MP-12.2`: the three measures of R4 with controller `policy` and their limits (at least 99, at least 90, 3 to 12 %
  of `right_hand`), each with its verdict just inside and just outside; without `--r4` the report is as before.
- [ ] **Step 3: implement. Step 4: run**: pass. **Step 5: commit** `feat(cli): compare the measures of r4`.

If P11 is not merged when everything else is done, this task moves to a small PR of its own after P11's merge, and "Needs Jann" says so.

## Coverage of the spec

| Spec | Task | Spec | Task |
|---|---|---|---|
| §5.1 code, shared parts | 3, 8 | §5.7 episode | 5 |
| §5.2 schedule, reference | 2, 5 | §5.8 evaluation | 6, 7, 9 |
| §5.3 layout | 5 | §5.9 training, smoke | 9, 10 |
| §5.4 target | 5 | §6 contract | 1, 2 |
| §5.5 reward, tuning | 5, 10 | §7 tests | in every task |
| §5.6 settings, levels | 4 | §8 comparison | 11 |
