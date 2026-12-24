# P07 Metrics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** one library that turns recorded episodes into the measures of R1 to R4, and the command
`motion measure`, which writes them to a results file.

**Architecture:** `crates/motion-metrics` holds an episode in memory; `Measured` refuses a broken one
and cuts it at the fall; every metric turns a `Measured` into totals that can be added, and values are
computed only from the totals of a whole point. The module `measure` reads scenes and episodes from
files and groups them into points. `crates/motion-cli` only parses, adds provenance and writes.

**Tech Stack:** Rust 1.99.1, `motion-formats`, `glam` 0.33 (`f64` types), `thiserror`; `tempfile` for
tests; `clap`, `anyhow`, `tracing` and `motion-provenance` in the command.

**Spec:** `docs/specs/phases/P07-metrics.md` (called "the spec" below; §n means its section n).
`docs/contracts/strikes.md`, `episode.md`, `scene.md` and `results.md` bind as well.

## Files and areas this phase touches

- New: `crates/motion-metrics/**`, `crates/motion-cli/src/commands/measure.rs`,
  `crates/motion-cli/tests/measure.rs`
- Changed: `Cargo.toml` (`[workspace.dependencies]` only), `Cargo.lock`, `crates/motion-cli/Cargo.toml`,
  the enum of commands of `motion-cli`, `docs/status.md`
- No protected path. `crates/motion-formats/**` is protected and is not changed.
- `crates/motion-cli` and `crates/motion-provenance` are created by P04 in a PR of its own (settled
  between P02 and P04). Task 8 starts once it is on `main`; tasks 1 to 7 do not need it.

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

**MP-07 Metrics**
- MP-07.1 From episode records, the metrics compute: helper share (mean upward helper force over
  body weight), falls per simulated minute, mean joint position error against a clip, foot sliding
  while planted, and peak and spread of limb speed.
- MP-07.2 Strike reports are found in episode records as the P01 contract defines them.
- MP-07.3 Each metric has a test on a synthetic episode with a known answer.
- MP-07.4 `motion measure <scene list>` writes a results file.

**Rules for every task**

- Tests first. A test that proves an AC has `// AC: MP-07.n` directly above `#[test]`; a test of a
  metric with a known answer is tagged `// AC: MP-07.1, MP-07.3`.
- Library code: no `unwrap`, `expect`, `panic`, `print`, `allow`; every public item documented; clippy
  pedantic is an error; `#[expect(…, reason = "…")]` only with a real reason. Files below 400 lines
  where possible, functions below 50. Prefer returning new values over changing arguments.
- `motion-metrics` depends on `motion-formats`, `glam` and `thiserror` only; never on Rapier, a clip
  crate, a viewer or `tracing`.
- Sums and geometry are in `f64`. Nothing divides by 0: a value that cannot be computed is left out,
  never written as 0 or NaN.
- Tests compare with tolerances, never exact floats, except counts. Paths through `std::path`; no OS
  assumptions.
- Tests are one binary `tests/metrics/main.rs` with one module per task and `support.rs`. Synthetic
  data says so in its file.
- Commits: `feat(metrics): …` (Task 8 `feat(cli): …`), summary at most 72 characters, footers
  `Refs: MP-07.n`, `Phase: P07`, `Co-Authored-By: Claude Code <noreply@anthropic.com>`.
- Before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo nextest run -p motion-metrics --locked`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`. Never push.

## Review Focus

Inputs the spec implies that are easy to miss; each has a test in the task named.

- An episode of 0 steps, or one that falls in step 0: counts and times are written as 0, ratios are
  left out (Task 2).
- All episodes of a point broken: counts only, `strikes` 0 per striker, attempts all missed (Tasks 2, 6).
- Rounding to `f32`: a found strike barely extends or is barely fast enough, and `strike::validate`
  must still accept the report (Task 5).
- A second episode of a point recorded with an edited body, clip or shove: an error that names the
  file, not a silent mix (Task 7).
- A failure half way through writing, or an existing report in `--strikes`: no new file stays (Task 8).

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. `episodes` counts every episode of the point, broken ones included; `broken_episodes` is a part of it.
2. `Episode::new` checks collected steps by running them through `EpisodeWriter` into `io::sink()`, so
   the rules are exactly those of the file format and no protected code changes.
3. Whether a step extends, and its speed, are judged on the `f32` numbers that the report will hold,
   as `strike::validate` does.
4. The shoulder is carried by the limb's uppermost part, like every joint position (§5.6).
5. A caller says with `StrikeMode` whether strikes are skipped, searched or taken from attempts.
   Skipping is how a body whose striker has no limb still gets its other metrics.
6. The clip hashes of the headers of a point must be equal too: another clip is another run.
7. Log lines leave the library as typed `Note` values, since it does not depend on `tracing`.
8. The logic of the command is in `motion_metrics::measure` (decision 0007: the work is in the phase's
   library crate). The command adds provenance, logs and writes.
9. Contacts whose impulses add up to 0 or less are averaged plainly.

## File structure

```text
crates/motion-metrics/
  Cargo.toml, README.md
  src/lib.rs            module list and the crate docs
      error.rs          MetricsError
      episode.rs        Episode
      broken.rs         BrokenAt, first_broken
      fall.rs           FallRule
      measured.rs       Measured: not broken, cut at the fall
      geometry.rs       private: f64 vectors and quaternions of the records, points carried by a part
      totals.rs         Input, StrikeMode, Totals, the private trait Metric and its registration
      counts.rs         episodes, broken, falls, measured time
      helper.rs         helper share, body weight
      sliding.rs        foot sliding
      joint_error.rs    Reference, PartPose, joint error and drift
      strikes.rs        DETECTION, check_strikers, report
      strikes/{limb,search}.rs
      limb_speed.rs     peak and spreads
      measure.rs        Request, Measurement, Note, run
      measure/{scenes,episodes,points}.rs
  tests/metrics/{main,support,episode,fall,helper,sliding,joint_error,strikes,strike_oracle,limb_speed,measure}.rs
```

---

### Task 1: The crate, the episode and broken episodes

**Files:** create `Cargo.toml`, `README.md`, `src/{lib,error,episode,broken,geometry}.rs`,
`tests/metrics/{main,support,episode}.rs` in `crates/motion-metrics/`; modify the root `Cargo.toml`:
`glam = { version = "0.33", default-features = false, features = ["std"] }` (plus the feature of
the `f64` types if 0.33 has one) and
`motion-metrics = { path = "crates/motion-metrics" }`. `Cargo.lock` keeps `glam` 0.33.12 and gains no
other version.

**Interfaces — produces:**

```rust
pub enum MetricsError {                       // thiserror; later tasks add variants
    Format(#[from] FormatError),
    Broken { at: BrokenAt },
}
pub struct Episode { /* header, steps, end; private */ }
impl Episode {
    pub fn new(header: Header, steps: Vec<Step>, reason: EndReason) -> Result<Self, FormatError>;
    pub fn read<R: Read>(reader: EpisodeReader<R>) -> Result<Self, FormatError>;
    pub fn header(&self) -> &Header;  pub fn steps(&self) -> &[Step];  pub fn end(&self) -> End;
}
pub enum BrokenAt { Start, Step(u32) }        // Display: "the start", "step 3"
pub fn first_broken(episode: &Episode) -> Option<BrokenAt>;
// tests/metrics/support.rs
pub fn walker() -> Body;
pub fn header() -> Header;                    // the walker at rest, flat ground, scene "flat"
pub fn episode(steps: u32, change: impl Fn(u32, &mut Step)) -> Episode;   // Finished
pub fn episode_with(header: Header, steps: u32, reason: EndReason, change: impl Fn(u32, &mut Step)) -> Episode;
pub fn index(part: &str) -> usize;            // in the walker
pub fn ground_contact(part: &str, point: [f32; 3]) -> Contact;  // normal +Y, impulse 1
```

The synthetic body `walker`, 50 kg, all shapes balls of radius 0.0625, friction 0.8, no motors that
matter. With gravity `[0, -10, 0]` it weighs 500 N. Physics otherwise as in the example episode
(60 steps per second).

| Part | Mass | Position | Roles | Joint to parent, anchor |
|---|---|---|---|---|
| `pelvis` | 10 | 0, 1, 0 | `Pelvis` | |
| `chest` | 20 | 0, 1.5, 0 | `Chest` | `spine` to `pelvis`, 0, 1.25, 0 |
| `head` | 5 | 0, 1.875, 0 | `Head` | `neck` to `chest`, 0, 1.75, 0 |
| `arm` | 3 | 0.5, 1.5, 0 | | `shoulder` to `chest`, 0.25, 1.5, 0 |
| `hand` | 2 | 1, 1.5, 0 | `Striker` | `wrist` to `arm`, 0.75, 1.5, 0 |
| `left_foot` | 5 | 0.25, 0.0625, 0 | `Foot` | `left_hip` to `pelvis`, 0.25, 1, 0 |
| `right_foot` | 5 | -0.25, 0.0625, 0 | `Foot` | `right_hip` to `pelvis`, -0.25, 1, 0 |

- [ ] **Step 1: Failing tests** (`MP-07.1`):
  - an episode written with `EpisodeWriter` and read with `Episode::read` equals `Episode::new` of the
    same header, steps and reason; a stream cut before `end` gives `FormatError::Incomplete`;
  - `Episode::new` refuses a step with a wrong number, one with a part too few, and an invalid header;
    0 steps are accepted;
  - `first_broken` is `Some(Start)` for a NaN in `start`; `Some(Step(n))` for NaN or infinity in the
    last step only, in each of `position`, `rotation`, `velocity`, `angular_velocity`, helper `force`,
    helper `torque`, contact `point`, `normal`, `impulse`; the first of two is named;
  - a rotation of zeros and one of length 1.02 are broken, one of length 1.005 is not;
  - NaN in `targets` and in `rewards` is not broken.
- [ ] **Step 2:** `cargo nextest run -p motion-metrics` fails to compile. **Step 3:** Implement.
  `geometry` offers `vec3(&[f32; 3]) -> DVec3`, `quat(&[f32; 4]) -> DQuat` (normalised) and
  `carried(state: (DVec3, DQuat), offset: DVec3) -> DVec3`. **Step 4:** Tests pass.
- [ ] **Step 5:** Commit `feat(metrics): hold an episode in memory and find broken ones`.

### Task 2: The fall, the measured steps and the totals of a point

**Files:** create `src/{fall,measured,totals,counts}.rs`, `tests/metrics/fall.rs`; modify `src/{lib,error}.rs`.

**Interfaces — consumes:** Task 1. **Produces:**

```rust
pub struct FallRule { /* private */ }
impl FallRule {
    pub fn new(body: &Body, ground: &Ground) -> Result<Self, FormatError>;
    pub fn is_fallen(&self, step: &Step) -> bool;      // P09 and P10 end episodes with it
}
pub struct Measured<'a> { /* private */ }
impl<'a> Measured<'a> {
    pub fn of(episode: &'a Episode) -> Result<Self, MetricsError>;   // Broken { at }
    pub fn header(&self) -> &'a Header;
    pub fn steps(&self) -> &'a [Step];                 // those before the fall
    pub fn fall(&self) -> Option<u32>;
    pub fn seconds(&self) -> f64;                      // steps / steps_per_second
}
pub enum StrikeMode<'a> { Skip, Search, Attempts(&'a [Attempt]) }
pub struct Input<'a> { pub episode: &'a Episode, pub strikes: StrikeMode<'a> }  // Task 4 adds `reference`
pub struct Totals { /* one field per metric */ }       // Default, Clone, Debug
impl Totals {
    pub fn of(input: &Input<'_>) -> Result<Self, MetricsError>;
    pub fn add(self, other: Self) -> Self;
    pub fn measures(&self, conditions: &Conditions) -> Result<Vec<Measure>, MetricsError>;
}
// private to the crate
trait Metric: Default {
    fn of(input: &Input<'_>, measured: &Measured<'_>) -> Result<Self, MetricsError>;
    fn broken(input: &Input<'_>) -> Result<Self, MetricsError> { Ok(Self::default()) }
    fn add(self, other: Self) -> Self;
    fn values(&self) -> Vec<Value>;
}
struct Value { name: &'static str, value: f64, unit: &'static str, part: Option<String> }
```

A small `macro_rules! metrics` in `totals.rs` takes lines `field: Type,` and writes the struct and the
loops over its fields, so that registering a metric is one line. `Totals::of` calls `Metric::broken` for
a broken episode and is no error then. `measures` adds the condition `part` where a value has one;
`MetricsError::ReservedCondition { name }` when the given conditions already have `part`.
`Counts` gives `episodes`, `broken_episodes`, `falls` (`count`), `measured_time` (`s`) and
`falls_per_minute` (`1/min`, left out when no time was measured).

- [ ] **Step 1: Failing tests of the rule** (`MP-07.1, MP-07.3`), pelvis at rest at 1 m:
  - ground contact of `pelvis`, of `chest` and of `head` in step 7 of 10: `fall() == Some(7)`, 7 measured
    steps; of `hand` and `left_foot`: no fall; `chest` touching `Part(hand)`: no fall;
  - pelvis at height 0.49 falls and at 0.51 does not, on flat ground;
  - on a `Bumpy` ground of cell 1 and size 2 with height 0.5: at a grid point the limit is that point's
    height + 0.5, in the middle of a cell the mean of its four corners + 0.5, both read from
    `ground::heights`; outside the grid 0.5; exactly on the far edge works; `Bumpy` with height 0 acts as flat;
  - `EndReason::Fell` without a falling step in 10 steps: `Some(10)`, all 10 measured; with one in step 4:
    `Some(4)`; a fall in step 0: no measured step.
- [ ] **Step 2: Failing tests of the totals**: 3600 steps with a fall in step 1800, added to 1800
  steps without one: `falls` 1, `measured_time` 60, `falls_per_minute` 1; adding in the other order gives
  the same; 0 steps, and a fall in step 0: counts and `measured_time` 0 are there and `falls_per_minute`
  is not; one broken and one good episode: `episodes` 2, `broken_episodes` 1, no fall of the broken one
  even if it falls before it breaks; only broken ones: counts only; every measure carries the given
  conditions; conditions with `part` are refused.
- [ ] **Step 3:** Fail, implement, pass. **Step 4:** Commit
  `feat(metrics): find the fall and add up the episodes of a point`.

### Task 3: Helper share and foot sliding

**Files:** create `src/{helper,sliding}.rs`, `tests/metrics/{helper,sliding}.rs`; modify
`src/{lib,error,totals}.rs`.

**Interfaces — consumes:** `Metric`, `Measured`, `geometry`. **Produces:**
`pub(crate) fn helper::body_weight(header: &Header) -> Result<f64, MetricsError>` (N; `NoWeight` when it is 0)
and `pub(crate) fn helper::share(step: &Step, weight: f64) -> f64` (0 or more; Task 5 uses both).
Values: `helper_share` (`%`); `footsteps` (`count`, always), `foot_sliding` (`mm per footstep`).

- [ ] **Step 1: Failing tests, helper** (`MP-07.1, MP-07.3`): 250 N up in every step is 50 %; 250 N in one
  half and −400 N in the other is 25 %; a sideways force counts nothing; steps after the fall count
  nothing; 100 steps at 50 % added to 300 steps at 10 % are 20 %, not 30 %; gravity 0 gives `NoWeight`;
  no measured step: left out.
- [ ] **Step 2: Failing tests, sliding** (`MP-07.1, MP-07.3`). `left_foot` touches at its lowest point:
  - moved 1 mm along x per step while it touches in steps 0 to 10: 1 footstep, 10 mm (step 0 never slides);
  - forth and back 1 mm: the way counts, not the distance;
  - a ball rolling without slipping, with the contact at its lowest point in every step, its centre moving
    1 mm per step: below 0.01 mm per footstep over 10 mm of way;
  - a foot turning about Y by 0.1 rad per step with a contact 0.05 m from its centre: 10 slides of
    `2·0.05·sin(0.05)` m;
  - a point moving along the normal only: 0; a slope normal takes out exactly the part along it;
  - two contacts with slides 1 mm and 4 mm and impulses 3 and 1: 1.75 mm;
  - touching 0–4 and 7–11 (gap of 2): one footstep, and no slide is counted across the gap; 0–4 and 8–12
    (gap of 3): two; 2 touching steps only: none, and their slide is left out;
  - a run cut by the fall counts; both feet add up; another part or a contact with a part counts
    nothing; a body without `Foot`: `footsteps` 0 and no `foot_sliding`.
- [ ] **Step 3:** Fail, implement, pass. **Step 4:** Commit `feat(metrics): measure helper share and foot sliding`.

The slide of step `n` for a contact at `c`: `local = R(n)⁻¹·(c − p(n))`, `d = c − (p(n−1) + R(n−1)·local)`,
the length of `d − n̂·(d·n̂)` with `n̂` the normalised normal.

### Task 4: Joint position error and drift

**Files:** create `src/joint_error.rs`, `tests/metrics/joint_error.rs`; modify `src/{lib,error,totals}.rs` and the
`Input` literals of earlier tests (a helper `support::input(&Episode)` keeps that to one place).

**Interfaces — produces:**

```rust
pub struct PartPose { pub position: [f32; 3], pub rotation: [f32; 4] }
pub struct Reference { /* private */ }
impl Reference {
    /// One entry per step, in body order; `None` where the clip has no pose.
    pub fn new(steps: Vec<Option<Vec<PartPose>>>) -> Self;
}
pub struct Input<'a> { …, pub reference: Option<&'a Reference> }
```

A reference shorter than the episode has no pose for the rest; a longer one is allowed. Compared
poses with a wrong number of parts, a number that is not finite or a rotation whose length differs from 1
by more than 1e-2 give `MetricsError::Reference { step }`. Values: `compared_time` (`s`, always),
`joint_error` and `pelvis_drift` (`cm`). A body without joints has no `joint_error` but has a drift.

- [ ] **Step 1: Failing tests** (`MP-07.1, MP-07.3`): the same pose: 0 and 0; the whole reference moved by
  (0.3, 0.5, 0.4): error 0, drift 50 cm (height does not count); `hand` moved by 0.06 m in x: 6/6 = 1 cm
  over the walker's 6 joints; `arm` turned by 90° about Z in place moves only the shoulder anchor, by
  `0.25·√2` m; body and reference both turned by the same yaw: 0, only one turned by 180°: the mean of twice
  each joint's horizontal distance from the pelvis; a reference of 5 poses, two of them `None`, for 10
  steps: `compared_time` 3/60; steps after the fall are not compared; episodes of 10 and 30 compared steps
  weigh 1 to 3; no reference: `compared_time` 0 and neither value; each refusal.
- [ ] **Step 2:** Fail, implement, pass. **Step 3:** Commit `feat(metrics): measure the joint error against a clip`.

### Task 5: The strike detector

**Files:** create `src/strikes.rs`, `src/strikes/{limb,search}.rs`, `tests/metrics/{strikes,strike_oracle}.rs`;
modify `src/{lib,error}.rs`.

**Interfaces — consumes:** `Measured`, `helper::{body_weight, share}`, `geometry`. **Produces:**

```rust
pub const DETECTION: Detection = Detection { min_speed: 3.0, min_gap: 15, window: 6 };
/// Refuses a body with a `Striker` that is also `Chest` or `Pelvis`: `StrikerWithoutLimb { part }`.
pub fn check_strikers(body: &Body) -> Result<(), MetricsError>;
/// The report of one episode, valid by `strike::validate`; a broken episode is `Broken { at }`.
pub fn report(episode: &Episode, file_name: &str, detection: &Detection, attempts: Option<&[Attempt]>)
    -> Result<Strikes, MetricsError>;
pub(crate) fn check_attempts(body: &Body, attempts: &[Attempt]) -> Result<(), MetricsError>;
pub(crate) fn find(measured: &Measured<'_>, detection: &Detection, attempts: Option<&[Attempt]>)
    -> Result<Vec<Strike>, MetricsError>;
```

Errors: `AttemptPart { attempt: usize, part: String }` (no such part, or no `Striker`),
`AttemptSteps { attempt: usize }` (`last_step` before `first_step`). A step `n` counts when `n >= window`,
it is measured, the tip is not at its shoulder, and it extends. In a search it is a strike when its speed
is at least `min_speed`, no counting step in `[n − min_gap, n)` is as fast or faster and none in
`(n, n + min_gap]` is faster. With attempts the strikes are in the order of the attempts; in a search by
step, then by the body's parts. Step arithmetic must not overflow for `u32::MAX`.

- [ ] **Step 1: Failing tests, one per rule** (`MP-07.2`), with the hand's velocity set per step and the
  body at rest, so that +X extends (`MP-07.3` too where the answer is a number):
  a single peak of 5 m/s: `step`, `velocity`, `relative_velocity`, `direction` (1, 0, 0); the pelvis moving with
  2 m/s changes `velocity` and not the strike; −6 m/s next to a peak of 5 m/s is ignored; 2.9 m/s is none and
  3.0 is one; two equal peaks 15 steps apart: the earlier only, 16 apart: both; a plateau: its first step; a
  peak in step 5 is none, does not hide one in step 7, and one in step 6 counts; `momentum_change` with arm and hand moving
  (3 and 2 kg) at `step` and `step − 6`; the shoulder of a raised and turned arm; a tip at its shoulder;
  `helper_share` 0.5 at 250 N and 0 when pulling down; a peak after the fall is none, and a peak before it is
  found even if a faster one follows it.
- [ ] **Step 2: Attempts** (`MP-07.2`): the highest step in the range whatever its speed; without an extending
  step a miss; one that starts after the fall or ends past the episode; two attempts for one peak; an empty
  list; `last_step` `u32::MAX`; each error.
- [ ] **Step 3: Bodies** (`MP-07.2`): a second striker on the other side hitting in the same step comes in body
  order; `left_foot` as `Foot` and `Striker` has the pelvis as its end; a `Chest` that is a `Striker` is
  refused by name although `hand` is fine; no striker: an empty report; an episode shorter than `window`;
  0 steps; a broken episode.
- [ ] **Step 4: Oracle** (`MP-07.2`): `strike_oracle.rs` has a plain search written from the contract's text alone,
  with a small generator of its own (SplitMix64), over 200 random episodes of 0 to 120 steps with two
  strikers, speeds from a small set so that ties happen, random falls, settings and attempts; every report
  equals the oracle's steps, parts and attempt indexes and passes `strike::validate`.
- [ ] **Step 5: Rounding** (`MP-07.2`): directions almost at right angles to the velocity and speeds within one
  `f32` step of `min_speed` never give a report that `strike::validate` refuses.
- [ ] **Step 6:** Fail, implement, pass. **Step 7:** Commit `feat(metrics): find strikes in episodes`.

### Task 6: Limb speed

**Files:** create `src/limb_speed.rs`, `tests/metrics/limb_speed.rs`; modify `src/{lib,totals}.rs`.

**Interfaces — consumes:** `strikes::{find, check_strikers, check_attempts, DETECTION}`, `StrikeMode`. Values, each with
`part`: `strikes` (`count`) for every striker of the body, 0 included; `attempts` and `missed_attempts`
(`count`) for every striker when attempts were given; `peak_limb_speed` (`m/s`), `peak_limb_speed_spread` and
`momentum_change_spread` (`%`), as §5.7 defines them.

- [ ] **Step 1: Failing tests** (`MP-07.1, MP-07.3`): peaks of 4, 5 and 6 m/s over two episodes: peak 5,
  spread 20 %; momentum changes known by hand give their own spread; one strike: a peak and no spreads;
  none: `strikes` 0 only; momentum changes of 0: no momentum spread; attempts 3 with 2 strikes: 1 missed;
  two strikers stay apart; `StrikeMode::Skip` gives none of these values; a broken episode with 3 attempts:
  3 attempts, 3 missed, `strikes` 0; bad attempts are an error for a broken episode too; a striker without a
  limb is an error unless skipped, and with `Skip` the other metrics are there.
- [ ] **Step 2:** Fail, implement, pass. **Step 3:** Commit `feat(metrics): measure the peak and spread of limb speed`.

### Task 7: From files to the values of a results file

**Files:** create `src/measure.rs`, `src/measure/{scenes,episodes,points}.rs`, `tests/metrics/measure.rs`; modify
`src/{lib,error}.rs`, `Cargo.toml` (`tempfile` as a dev-dependency).

**Interfaces — produces:**

```rust
pub struct Request<'a> {
    pub scenes: &'a [PathBuf], pub episodes: &'a Path,
    /// The commit of the measuring program.
    pub commit: &'a str,
    /// Whether to return a strike report per episode.
    pub reports: bool,
}
pub struct Measurement {
    pub physics: PhysicsSettings, pub seeds: Vec<u64>,          // sorted, each once
    pub values: Vec<Measure>,
    pub reports: Vec<(String, Strikes)>,                         // file name `<name>.strikes.json`
    pub notes: Vec<Note>,
}
pub enum Note { EpisodeSkipped { file: String, scene: String }, StrikesSkipped { scene: String, part: String },
                NoReference }                                    // Display; NoReference: once, while clips are not read
pub fn run(request: &Request<'_>) -> Result<Measurement, MeasureError>;
pub enum MeasureError { … }                                      // thiserror; every variant names the file or scene
```

Only one episode is in memory at a time; headers are kept. Files are taken in the order of their names,
points in the order of the scenes and then of their first episode. An episode of an unnamed scene is
skipped after its header. Conditions of a value: the header's, `scene`, `controller`, and `episode_commit` when the
episodes' commit is not `request.commit`.

- [ ] **Step 1: Failing tests, the good path** (`MP-07.4`), files in a `tempfile` folder with a space in its name:
  a scene file and a folder of scenes; two scenes, two conditions, two seeds: the points, their conditions and
  values known by hand; missing and empty header conditions are one point; `seeds` sorted and once;
  a scene that differs in `seed` and `helper` from its file is accepted; an episode of another scene is
  skipped with a note, also when it is cut off after its header; a broken episode is counted and has no report;
  `episode_commit` only for another commit; reports pass `strike::validate` and name their episode; a striker
  without a limb: a note and no strike values.
- [ ] **Step 2: Failing tests, one per error** (`MP-07.4`), each checks that the message names the file or scene: no
  scene in a folder; a path that does not exist; a broken scene file; two scenes with one name; a scene without an episode; an episode
  cut off; a file that is no episode; each reserved condition `scene`, `controller`, `part`, `episode_commit`;
  two controllers in a point; the same header twice; a scene edited since (a shove, `steps`, the ground);
  within a point another helper, another body, another clip hash; other physics (the message names the keys);
  another commit among the episodes; reports asked for a striker without a limb.
- [ ] **Step 3:** Fail, implement, pass. **Step 4:** Commit `feat(metrics): measure the episodes of a list of scenes`.

### Task 8: `motion measure`

Starts when P04's PR with `crates/motion-cli` and `crates/motion-provenance` is on `main`: merge
`origin/main` first and use the names found there.

**Files:** create `crates/motion-cli/src/commands/measure.rs`, `crates/motion-cli/tests/measure.rs`; modify the enum of
commands, `crates/motion-cli/{Cargo.toml,README.md}`. The test takes the synthetic episodes from
`crates/motion-metrics/tests/metrics/support.rs` with `#[path]`.

**Interfaces — consumes:** `measure::{run, Request, Measurement, Note}`, the provenance helper.
`motion measure <scenes>… --episodes <folder> --out <file> [--strikes <folder>]`; `--episodes` and `--out` are required.

- [ ] **Step 1: Failing tests on the binary** (`MP-07.4`): a run over two scenes writes a file that `results::load`
  accepts, with the known helper share, the seeds, the physics of the headers and the command line; `--strikes`
  writes the reports, creating the folder; notes are on stderr; an error of the measurement, an existing `--out`,
  an existing report and a missing `--episodes` each give a failure, leave existing files unchanged and write
  no new file, a failing write of `--out` (its folder is missing) included.
- [ ] **Step 2:** Implement: all texts are made before the first file is written; files are opened with `create_new`, the results file last;
  when one fails, those written by this run are removed. **Step 3:** Tests pass.
- [ ] **Step 4:** Commit `feat(cli): add motion measure`.

**The clip reference (§7 step 4)** is not part of these tasks. If P03's sampler is on `main` when Task 8 is done, a
task for it is added to this plan; otherwise P08 adds it, as the spec says.
