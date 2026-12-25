# P02 Doll and World Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a body file becomes a doll in a Rapier world that steps at 1/60 s, repeats bit for bit and
hands out episode steps; with the human body and `motion bench`.

**Architecture:** one library crate, `crates/motion-sim`. `Doll` puts a `Body` into a
`PhysicsWorld`; `World` owns one doll in one scene and is stepped by its caller with `Controls`,
filling an `episode::Step`. The command `motion bench` is a thin module in `crates/motion-cli` (P04).

**Tech Stack:** Rust 1.99.1, `rapier3d` `=0.36.1`, `motion-formats`, `thiserror`, `tracing`;
`cargo_metadata` as a dev-dependency.

**Spec:** `docs/specs/phases/P02-doll-and-world.md` (called "the spec" below; §n means its section n).

## Files and areas this phase touches

- New: `bodies/human.body.ron`, `crates/motion-sim/**`, `crates/motion-cli/src/commands/bench.rs`,
  `crates/motion-cli/tests/bench.rs`, and `docs/results/doll-step-time.json` in a later PR
- Changed: root `Cargo.toml` (dependencies only), `Cargo.lock`, `README.md`, `docs/status.md`, one
  line each in the command enum of `crates/motion-cli`
- No protected path. Two PRs: task 1 on `fix/human-body` (a `phase/` branch would demand every AC),
  the rest on `phase/P02-doll-and-world`.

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

**MP-02 Doll and world**
- MP-02.1 A body file builds a doll in a Rapier world: one rigid body and collider per part, one
  joint per joint entry, motors with the file's gains and torque limits.
- MP-02.2 `bodies/human.body.ron` describes a human of about 70 kg with 15 parts, and passes the
  body file validator.
- MP-02.3 The world steps at 1/60 s with the settings of G1; flat ground and a bumpy ground of ±5 cm
  are available by scene.
- MP-02.4 Determinism: two runs of the same scene give identical states at every step (G3).
- MP-02.5 Falling on bumps for 10 s gives no non-finite value, and the 99th-percentile joint gap is
  below 10 mm.
- MP-02.6 `motion bench` measures step time for 1, 9 and 30 dolls and writes a results file.

For every task as well:

- `CLAUDE.md` holds: no `unwrap`/`expect`/`panic` outside tests, no `allow` attributes, `#[expect]`
  only with a real reason, public items documented, small files, LF, no protected path changed.
- Library code never prints. Tests carry `// AC: <id>` directly above `#[test]`.
- Commits: `feat(sim): …` with the footers `Refs:`, `Phase: P02` and the Claude trailer.
- Integration tests are one binary per crate: `tests/sim/main.rs` with `#![cfg(test)]` and a module
  per subject, like `crates/motion-formats/tests/formats/`.

## Review Focus

1. A simulation that goes non-finite: Rapier 0.36.1 rolls the body back to its last finite pose,
   zeroes its velocity and disables it (`Quarantine`), so the episode would look healthy. The part
   must read NaN from that step on (tasks 4 and 7).
2. A swapped x and z in the heightfield: heights must match where x and z differ (task 3).
3. A push or a helper that stays on after its step (task 7).
4. A `step` buffer from another body, or with old rewards and contacts in it (task 7).
5. `motion bench` with `--dolls 0`, a repeated count, an existing `--out` or no git: a clear error
   **before** minutes of measuring, and nothing overwritten (tasks 9 and 10).

## File structure of `crates/motion-sim`

| File | Job |
|---|---|
| `build.rs` | passes cargo's `PROFILE` on as `MOTION_BUILD_PROFILE` |
| `src/lib.rs` | module list, re-exports of `World`, `Controls`, `Push`, `SimError` |
| `src/error.rs` | `SimError` |
| `src/convert.rs` | private: arrays of the formats to and from Rapier's vectors and rotations |
| `src/settings.rs` | settings of G1; settings into a `PhysicsWorld` |
| `src/ground.rs` | a `Ground` as a collider |
| `src/doll.rs`, `src/doll/build.rs`, `src/doll/filter.rs` | a `Body` in the world; its construction; the pairs that never touch |
| `src/contacts.rs` | Rapier's contacts as `episode::Contact` |
| `src/start.rs` | the start states of a scene, and the checks of given ones |
| `src/controls.rs` | `Controls`, `Push` and their checks |
| `src/world.rs` | `World`, `empty_step` |
| `src/run.rs` | `run_scene` |
| `src/bench.rs` | the measurement, `percentile` |
| `tests/sim/*.rs` | behaviour tests; `support.rs` holds loaders of the two bodies and scene builders |

---

### Task 1: The human body (PR of its own, branch `fix/human-body`)

**Files:** Create `bodies/human.body.ron`, `crates/motion-sim/{Cargo.toml,README.md,src/lib.rs}`,
`crates/motion-sim/tests/sim/{main.rs,support.rs,human.rs}`. Modify `Cargo.toml` (the line
`motion-sim = { path = "crates/motion-sim" }`), `Cargo.lock`.

**Interfaces:** Produces `bodies/human.body.ron`; `support::human() -> Body` and
`support::doll() -> Body` (the contract's example). `lib.rs` has only its crate documentation.
Dependencies now: `motion-formats` as a dev-dependency.

- [ ] **Step 1: Failing tests** in `human.rs`, the first three tagged `// AC: MP-02.2`:
  - `the_human_loads_with_15_parts_of_about_70_kg`: `body::load` succeeds, 15 parts, 14 joints, 32
    axes, mass sum in 68.0..=72.0.
  - `left_and_right_mirror_each_other`: for every `left_*` part the `right_*` part has the same
    shape, mass, friction, roles and y, z, and the opposite x; for every `left_*` joint the
    `right_*` one has parent and child with swapped side, mirrored anchor, the same motors, the same
    limits about X, and about Y and Z `min = -left.max`, `max = -left.min`.
  - `the_lowest_point_is_on_the_ground`: the minimum over all parts of the lowest point of the
    shape is within 1e-6 of 0.
  - `the_human_is_the_table_of_the_spec`: a table in the test with every left and middle part and
    every left and middle joint of spec §5, limits in degrees, compared within 1e-5; damping is
    stiffness / 10 for every axis.
- [ ] **Step 2:** `cargo nextest run -p motion-sim` fails: the file is missing.
- [ ] **Step 3:** Write the body from the two tables of spec §5, limits in rad with 7 decimals.
  Parts in the order pelvis, chest, head, then left upper_arm, forearm, hand, thigh, shin, foot, then
  the right six; joints spine, neck, then left shoulder, elbow, wrist, hip, knee, ankle, then right.
  Axes of a joint in the order X, Y, Z. A comment at the top says: the T-pose, left is +X, where the
  numbers come from, and that every clip, layout and policy depends on the rest pose.
- [ ] **Step 4:** Tests pass; `cargo xtask gate --only fmt,clippy,docs,deny,lints,ac-trace` passes.
- [ ] **Step 5:** Commit `feat(sim): add the human body`.

### Task 2: Errors and settings

**Files:** Create `src/error.rs`, `src/settings.rs`, `tests/sim/settings.rs`. Modify `Cargo.toml`
of the crate (dependencies `motion-formats`, `rapier3d`, `thiserror`; dev `cargo_metadata`).

**Interfaces:** Produces

```rust
#[derive(Debug, thiserror::Error)] pub enum SimError {
    Format(#[from] FormatError),                     // body, scene, ground or settings are invalid
    Settings { keys: Vec<&'static str> },            // names the keys this build cannot run
}                                                    // later tasks add their variants
pub mod settings {
    pub const RAPIER_VERSION: &str = "0.36.1";
    pub const RAPIER_FEATURES: &[&str] = &["dim3", "f32", "std"];
    pub fn standard() -> PhysicsSettings;
    pub fn physics_world(settings: &PhysicsSettings) -> Result<PhysicsWorld, SimError>;
}
```

- [ ] **Step 1: Failing tests:**
  - `the_standard_settings_are_those_of_g1` (`// AC: MP-02.3`): 60, [0, -9.81, 0], `Impulse`, 8;
    the other four equal `IntegrationParameters::default()`; `validate()` passes.
  - `the_world_has_the_settings` (`// AC: MP-02.3`): `physics_world(&standard())` has `dt` =
    1/60, the gravity and all five parameters; settings with every number changed (30 steps, 3
    iterations, …) arrive too, so that no field is ignored.
  - `a_ball_falls_as_far_in_60_steps_as_in_one_second` (`// AC: MP-02.3`): 4.905 m ± 0.1.
  - `other_versions_features_and_joints_are_refused_by_name`: `Settings { keys }` is exactly
    `["rapier_version"]`, `["features"]`, `["joints"]`, and all three together.
  - `invalid_settings_are_refused`: 0 steps per second gives `Format`.
  - `the_version_and_features_are_those_cargo_resolved`: `cargo_metadata` with `--locked` and
    `--filter-platform` of the host; the node of `rapier3d` gives version and features; the features
    are reduced as `docs/contracts/results.md` says (`default` replaced by what it lists, without
    those another enabled feature turns on), using the package's feature table; equal to the two
    constants. The set `keep = enabled − default − ⋃ turned_on_by(enabled − default)`.
- [ ] **Step 2:** Run, fails to compile. **Step 3:** Implement. `physics_world` validates, then
  collects the refused keys. **Step 4:** Tests and `--only fmt,clippy,docs,lints` pass.
- [ ] **Step 5:** Commit `feat(sim): set up a rapier world from physics settings`.

### Task 3: The ground

**Files:** Create `src/convert.rs`, `src/ground.rs`, `tests/sim/ground.rs`.

**Interfaces:** Produces `ground::insert(world: &mut PhysicsWorld, ground: &Ground) ->
Result<ColliderHandle, SimError>`.

- [ ] **Step 1: Failing tests**, the first three tagged `// AC: MP-02.3`:
  - `a_ball_rests_on_the_flat_ground`: radius 0.1, dropped from 0.5 m, after 120 steps y = 0.1 ± 0.005.
  - `rays_hit_the_heights_of_the_grid`: size 10, cell 0.25, height 0.05, seed 7; at the grid points
    (3, 20), (20, 3), (33, 12), (10, 5) a ray cast down 1 mm beside the point hits within 1 mm of
    `HeightGrid::at(x, z)`. The test first asserts that at (3, 20) the swapped point (20, 3) differs
    by more than 5 mm.
  - `every_height_is_within_5_cm`: 200 rays over the ground hit within ±0.05.
  - `the_friction_is_that_of_the_scene`: read back from the collider, flat and bumpy.
  - `an_invalid_ground_is_refused`: a size that is not a whole number of cells gives `Format`.
- [ ] **Step 2:** Run, fail. **Step 3:** Implement: `Flat` is `SharedShape::halfspace(Y)`; `Bumpy`
  is `ColliderBuilder::heightfield(Array2::from_fn(n, n, |z, x| …), Vector::new(size, 1.0, size))`.
  A ray needs one `world.step()` first. **Step 4:** Pass, and the four quick gate checks.
- [ ] **Step 5:** Commit `feat(sim): add flat and bumpy ground`.

### Task 4: The doll

**Files:** Create `src/doll.rs`, `src/doll/build.rs`, `src/doll/filter.rs`, `tests/sim/doll.rs`,
`tests/sim/motors.rs`.

**Interfaces:** Consumes `settings::physics_world`. Produces

```rust
pub struct PairFilter;      // Default; implements PhysicsHooks, skips the `no_contact` pairs
pub struct Doll;
impl Doll {
    /// `body` must be valid and `states` have one entry per part.
    pub fn insert(world: &mut PhysicsWorld, filter: &mut PairFilter, body: &Body,
                  states: &[PartState]) -> Result<Self, SimError>;
    pub fn parts(&self) -> &[RigidBodyHandle];       // body order
    pub fn colliders(&self) -> &[ColliderHandle];    // body order
    pub fn joints(&self) -> &[ImpulseJointHandle];   // file order
    pub fn set_targets(&self, world: &mut PhysicsWorld, targets: &[Target]);
    pub fn states(&self, world: &PhysicsWorld, out: &mut Vec<PartState>);  // clears `out` first
    pub fn max_joint_gap(&self, world: &PhysicsWorld) -> f32;              // 0 without joints
}
pub fn rest_states(body: &Body) -> Vec<PartState>;   // the file's positions, at rest
```

New variants: `StateCount { expected: usize, found: usize }`. A missing joint part cannot happen in
a valid body; `insert` calls `body::validate` first, and resolves names with `part_index`, giving
`Format` rather than a panic.

- [ ] **Step 1: Failing tests** in `doll.rs`, those marked * tagged `// AC: MP-02.1`, each for the
  example doll and the human where it applies:
  - *`one_rigid_body_collider_and_joint_per_entry`: the sets' lengths equal the file's.
  - *`masses_shapes_and_friction_are_those_of_the_file`: read back; mass within 1e-4 relative, after
    one step without gravity; a capsule lies along its axis (AABB).
  - *`joints_have_the_anchors_limits_gains_and_torque_limits_of_the_file`: from
    `ImpulseJoint::data`; `ForceBased`; no limit for exactly ±π; other axes and all translations
    locked; `contacts_enabled` false.
  - *`a_joint_may_name_its_child_before_its_parent`: the parts and joints of the doll reversed.
  - `parts_of_no_contact_pass_through_each_other`: two free parts of a body whose shapes overlap
    have no contact pair when listed, and one when not; the same with two dolls in one world.
  - `bodies_never_sleep`: after 300 steps lying on the flat ground no body sleeps.
  - `a_body_of_one_part_has_no_joint_gap`: gap 0, steps fine.
  - `the_joint_gap_is_the_distance_of_the_anchors`: one part moved by 0.3 m gives 0.3 ± 1e-5.
  - `a_part_that_went_non_finite_reads_nan`: a force of `f32::MAX` on one part, then two steps:
    that part's state is all NaN, stays NaN for 10 more steps, and `max_joint_gap` is NaN.
  - `states_of_the_wrong_length_are_refused`, `an_invalid_body_is_refused`.
- [ ] **Step 2: Failing tests** in `motors.rs`, gravity 0, the pelvis made fixed with
  `set_body_type`; all tagged `// AC: MP-02.1`:
  - `a_motor_holds_its_target`: every joint of the doll and of the human, one at a time, every axis
    at 40 % of its nearer limit, 180 steps, `angles::joint_angles` of the relative rotation within
    0.02 rad of the target. The shoulder of the example doll has a `frame` and two axes; add a copy
    of it with one axis.
  - `locked_axes_do_not_turn`: a torque of 5 N·m about each locked axis of the elbow; the angle about
    it stays below 0.02 rad.
  - `a_load_above_the_torque_limit_moves_the_joint_and_one_below_does_not`: the elbow with 70 N·m; a
    constant torque of 60 about its axis settles within 0.25 rad, one of 90 reaches the limit.
  - `a_motor_without_stiffness_or_torque_does_not_hold`: stiffness 0 and damping 0, and
    `max_torque` 0: the joint swings under a torque of 5, and all states stay finite.
- [ ] **Step 3:** Run, fail. **Step 4:** Implement.
  - Bodies: `RigidBodyBuilder::dynamic()`, pose and velocities from the state, `can_sleep(false)`;
    collider with `.mass(…)`, `.friction(…)`, capsules by `capsule_from_endpoints`.
  - Joints: `GenericJointBuilder::new(LOCKED_SPHERICAL_AXES | unlisted angular axes)`, both local
    frames `Pose { anchor − part position, frame or identity }`, per axis `limits`, `motor_model`,
    `set_motor`, `motor_max_force`, then `contacts_enabled(false)`.
  - The filter keeps the pairs as sorted `(ColliderHandle, ColliderHandle)`, returns `None` for
    them and the default flags for others; only colliders in a pair get
    `ActiveHooks::FILTER_CONTACT_PAIRS`. It works with `world.step_with_events(&filter, &())`.
  - Rapier's quarantine: we never disable anything ourselves, so a part whose body or collider is
    not enabled has failed: its state is all NaN. `f32::max` drops NaN: the gap must not.
- [ ] **Step 5:** Pass, and the four quick gate checks. **Step 6:** Commit
  `feat(sim): build a doll from a body file`.

### Task 5: The poses of the human

**Files:** Create `tests/sim/poses.rs`. A test-only task: it proves the body of task 1 with the doll
of task 4. When a pose fails, report it; do not change the body or a limit.

**Interfaces:** Consumes `Doll`, `settings`, `support::human`.

- [ ] **Step 1:** Tests, tagged `// AC: MP-02.2`:
  - `the_rest_pose_in_the_air_has_no_contacts`: the human 1 m up, one step, no contact pair of the
    narrow phase has a contact with `dist <= 0`.
  - `the_human_falls_when_it_only_holds_its_rest_pose` (no AC tag): on flat ground the pelvis is below 0.6 m
    within 300 steps; documents spec §5.
  - One test per pose of this table, each calling `holds(arm, elbow_degrees)`. `rx`, `ry`, `rz` turn
    about world axes by degrees; `hang = rz(-90)`; `arm` is the rotation of the left upper arm from
    the T-pose:

| Test | `arm` | Elbow |
|---|---|---|
| `holds_the_arm_hanging` | `hang` | 15 |
| `holds_a_swing_forward` | `rx(-30)·hang` | 25 |
| `holds_a_swing_back` | `rx(45)·hang` | 15 |
| `holds_a_guard` | `ry(-20)·rx(-45)·hang` | 125 |
| `holds_a_punch` | `ry(-90)` | 5 |
| `holds_a_punch_with_the_thumb_up` | `rx(-90)·hang` | 5 |
| `holds_a_punch_across` | `ry(-25)·rx(-90)·hang` | 5 |
| `holds_the_arm_to_the_side` | identity | 5 |
| `holds_the_arm_overhead_from_the_side` | `rz(80)` | 10 |
| `holds_a_chop_wind_up` | `rx(-150)·hang` | 90 |

  `holds`: gravity and settings of G1, chest fixed; upper arm, forearm and hand start turned by
  `arm` about the shoulder's anchor; shoulder targets `joint_angles(arm, shoulder)`, elbow target
  `-elbow` in rad, all others 0; 90 steps; the upper arm is within 15° of `arm`. Then 60 runs: an
  impulse of 8 N·s on the hand in a random direction (a fixed-seed generator in `support.rs`), 150
  steps; the upper arm is within 8° of where it had settled, in all 60.
- [ ] **Step 2:** Run in the dev profile and note the time; when the file takes over a minute in
  total, tell it in the report. **Step 3:** Commit `test(sim): prove the poses of the human`.

### Task 6: Contacts

**Files:** Create `src/contacts.rs`, `tests/sim/contacts.rs`.

**Interfaces:** Produces `contacts::read(world: &PhysicsWorld, colliders: &[ColliderHandle], ground:
ColliderHandle, out: &mut Vec<Contact>)`, clearing `out` first. The module is public so that it can
be tested without a `World`.

- [ ] **Step 1: Failing tests:**
  - `a_resting_ball_pushes_with_its_weight`: a body of one 2 kg ball on flat ground, after 120
    steps: one contact, part 0, `Ground`, normal (0, 1, 0) ± 1e-3, point y 0 ± 0.005 below the
    centre ± 1e-3, impulse 2·9.81/60 ± 2 %.
  - `the_point_moves_with_the_part`: the ball slides at 3 m/s without friction; the point is below
    the ball's centre **after** the step within 5 mm (one step is 50 mm).
  - `a_box_standing_turned_has_its_corners_as_points`: a box turned by 0.6 rad about Y at rest: every
    point is within 5 mm of a corner of its lower face in the world. Its impulses add up to its
    weight ± 2 %.
  - `two_parts_touch_once_with_the_lower_index_first`: part 1 resting on part 0: `part` 0, `other`
    `Part(1)`, the normal points down (from 1 to 0); again with the parts listed the other way round,
    where it points up.
  - `contacts_are_ordered_by_part_and_then_ground_first`: the human lying after 200 steps on bumps:
    the keys are sorted, all impulses above 0, at least 3 contacts.
  - `the_impulses_are_not_those_of_the_plain_manifolds`: on bumps the sum of the impulses of a lying
    human over 60 steps is its weight times 1 s ± 10 %.
- [ ] **Step 2:** Run, fail. **Step 3:** Implement with `contact_pairs()`,
  `solver_manifolds()`, `data.solver_contacts`, impulse from
  `manifold.points[contact_indices()[0]].data.impulse`, `anchor1`/`anchor2` of the part's side
  carried by the body's pose after the step; `data.normal` points from the first to the second
  collider. Stable sort by `(part, other)`, `Ground` before parts.
  **Step 4:** Pass, quick gate checks. **Step 5:** Commit `feat(sim): read contacts as episode records`.

### Task 7: The world

**Files:** Create `src/start.rs`, `src/controls.rs`, `src/world.rs`, `tests/sim/start.rs`,
`tests/sim/world.rs`. Modify `lib.rs`, the crate's `Cargo.toml` (`tracing`).

**Interfaces:** Produces, besides what spec §6.3 lists with its exact signatures:

```rust
pub struct Push { pub part: usize, pub force: [f32; 3] }
impl Controls { pub fn rest(body: &Body) -> Self; }
pub fn empty_step() -> Step;                 // a buffer for `World::step`
// SimError gains:
StartMissing, StartNotWanted,                // `Clip` without states, `Rest` with them
StartNotFinite { part: usize }, StartRotation { part: usize },   // not of length 1 within 1e-3
TargetCount { expected: usize, found: usize }, PushPart { part: usize, parts: usize },
ControlNotFinite { what: &'static str },     // "targets", "helper" or "pushes"
```

- [ ] **Step 1: Failing tests** in `start.rs`:
  - `the_pelvis_starts_above_the_position`: a body whose pelvis is not over the origin, position
    (3, -2), yaw 0.7: pelvis at x 3, z -2 and its height of the file; the other parts keep their
    offsets turned by the yaw; every rotation is the yaw about Y; velocities 0. With yaw 90° a part
    in front (+Z) stands at +X.
  - `bumpy_ground_raises_the_start_by_its_height`: +0.05 in y, and no contact is deeper than 1 mm
    after the first step.
  - `a_clip_start_takes_the_states_given`: `start()` returns them, velocities too, not moved again.
  - `wrong_starts_are_refused`: the four variants and `StateCount`, one case each, a rotation of 0
    and a NaN velocity among them.
- [ ] **Step 2: Failing tests** in `world.rs`:
  - `a_step_reports_what_happened`: step numbers 0, 1, 2; `parts` equal the state after the step;
    targets and helper as given; `steps_done()`.
  - `an_episode_of_the_world_is_accepted_by_the_contract`: 30 steps with body, scene, settings and
    start of the world through `EpisodeWriter` and back.
  - `a_push_lasts_one_step`: in the air without gravity, 60 N on a 2 kg ball for one step gives
    0.5 m/s ± 1 %, and the same speed 10 steps later. Two pushes on one part add up.
  - `the_helper_lifts_the_pelvis_for_one_step`: the body's weight as an upward force holds the centre
    of mass at rest ± 0.01 m/s; a torque turns the pelvis about its axis; zeros afterwards do nothing.
  - `an_old_step_buffer_leaves_nothing_behind`: a buffer of the human with contacts and rewards gives,
    for the doll, the same `Step` as a new one, with `rewards` empty.
  - `wrong_controls_step_nothing`: too few and too many targets, NaN angle, infinite velocity, NaN
    helper, a push on part 5 of 5, a NaN push: the variant, `steps_done()` unchanged, the step buffer
    unchanged, and the next good step equals that of a world that never saw the bad ones.
  - `a_broken_simulation_is_no_error`: a push of `f32::MAX`: `step` returns `Ok`, the part is NaN from
    then on, and `max_joint_gap()` is NaN.
  - `an_invalid_body_or_scene_or_shove_is_refused` (`Format`).
  - `a_world_is_send`: a function `fn send<T: Send>()`.
  - `worlds_can_be_built_and_dropped_many_times`: 200 worlds, the last one's first 10 steps equal the
    first one's.
- [ ] **Step 3:** Run, fail. **Step 4:** Implement. Order in `new`: settings, body, scene,
  `check_with_body`, start, ground, doll; `tracing::warn!` for shoves and for a helper in the scene
  (spec §6.3). Order in `step`: check everything, targets, forces, `step_with_events`, take the forces
  off again, count, fill. Given rotations are normalised.
  **Step 5:** Pass, quick gate checks. **Step 6:** Commit `feat(sim): step one body in one scene`.

### Task 8: Running a scene, determinism, falls

**Files:** Create `src/run.rs`, `src/bench.rs` (only `percentile`), `tests/sim/run.rs`,
`tests/sim/determinism.rs`, `tests/sim/falls.rs`.

**Interfaces:** Produces

```rust
pub fn run_scene<C, F>(world: &mut World, steps: u32, controller: C, on_step: F)
    -> Result<EndReason, SimError>          // `Finished`, or `Stopped` when `on_step` breaks
where C: FnMut(&World, &mut Controls), F: FnMut(&Step) -> ControlFlow<()>;
/// Nearest rank: the smallest value with at least `share` of all values at or below it. NaN sorts
/// last, so it is not lost. `None` for no values.
pub fn percentile(values: &mut [f64], share: f64) -> Option<f64>;
```

Before each call of `controller` the controls are back at `Controls::rest`, so that no push or
helper is carried into the next step by accident.

- [ ] **Step 1: Failing tests:**
  - `run.rs`: calls alternate and see the right step count; a break after step 5 gives `Stopped` and
    `steps_done() == 5`; 0 steps gives `Finished` without a call; a push set once acts once; an error
    of the world comes back. `percentile` of 1..=100 at 0.5, 0.99 and 1.0 is 50, 99 and 100; one
    value; none; NaN among them comes out at 1.0.
  - `determinism.rs`, all `// AC: MP-02.4`, comparing every float by `to_bits` over 300 steps of the
    human on bumps with targets that change every step (sines per axis within limits) and pushes at
    steps 20 and 100: `the_same_scene_twice_is_the_same_bit_for_bit`;
    `a_world_stepped_in_between_changes_nothing` (another scene, stepped in turn);
    `another_thread_changes_nothing`. A fourth, `another_push_changes_the_states`, shows that the
    comparison can fail.
  - `falls.rs`, three tests `// AC: MP-02.5`, one per ground seed 1, 2, 3 (nextest runs them in
    parallel), over one function: the human at rest pose on `Bumpy { friction: 0.9, height: 0.05,
    cell: 0.25, size: 20.0 }`; 10 directions `k · 36°` in the ground plane; a push of 40 N·s on the
    chest as 2400 N in step 0; 600 steps through `run_scene`. Every float of every step is finite;
    after each run the chest is below 0.6 m; the 99th percentile of the 6000 values of
    `max_joint_gap()` is below 0.010 m. The largest value is printed for the PR.
- [ ] **Step 2:** Run, fail. **Step 3:** Implement. `max_joint_gap` is read in the controller of the
  next step or in an own loop: `on_step` has no world, so `falls.rs` steps the world itself if that is
  shorter. **Step 4:** Pass; note the time of `falls.rs` in the dev profile. **Step 5:** Commit
  `feat(sim): run a scene and prove determinism and falls`.

### Task 9: The measurement

**Files:** Create `build.rs`, `tests/sim/bench.rs`. Modify `src/bench.rs`.

**Interfaces:** Produces, in `bench`:

```rust
pub const BUILD_PROFILE: &str = env!("MOTION_BUILD_PROFILE");   // "release" or "debug"
pub const GROUND_SEED: u64 = 7;
pub struct Plan;                                                // checked counts and steps
impl Plan { pub fn new(dolls: &[u32], steps: u32) -> Result<Self, SimError>; }
pub struct StepTime { pub dolls: u32, pub median_ms: f64, pub p99_ms: f64 }
pub fn run(body: &Body, plan: &Plan) -> Result<Vec<StepTime>, SimError>;
pub fn measures(times: &[StepTime]) -> Vec<Measure>;            // two per entry
```

New variant `BenchPlan { reason: &'static str }`: no counts, a count of 0, a count twice, 0 steps.

- [ ] **Step 1: Failing tests:** `a_plan_refuses_nonsense` (each of the four);
  `the_bench_times_every_number_of_dolls` (`// AC: MP-02.6`; the human, `[1, 9, 30]`, 5 steps: three
  entries in order, all times finite and above 0, median ≤ p99); `the_measures_are_named` (names
  `step_time_median` and `step_time_p99`, unit `ms`, conditions `dolls` as a number and `build`);
  `the_dolls_fall_and_lie_on_the_bumps`: a function shared with `run` that builds the dolls; after 300
  steps every chest is below 0.6 m and above -0.1 m, and no joint gap is NaN.
- [ ] **Step 2:** Run, fail. **Step 3:** Implement: `ceil(sqrt(n))` dolls per row, 2.5 m apart,
  centred, on bumps of ±5 cm, cell 0.25, friction 0.9, size the larger of 40 m and the rows plus 10 m
  on each side; each chest gets 40 N·s once, in the direction `0.7·k` rad; 60 steps that do not count;
  then per step `Instant` around: set all targets to rest, forces on and off for every doll as
  `World::step` does, Rapier's step. What `World::step` and the bench both do is one function, used by
  both. `build.rs` prints `cargo::rustc-env=MOTION_BUILD_PROFILE=<PROFILE>` and
  `cargo::rerun-if-changed=build.rs`.
  **Step 4:** Pass, quick gate checks. **Step 5:** Commit `feat(sim): measure the time of a step`.

### Task 10: `motion bench`

Starts when P04's PR with `crates/motion-cli` and `crates/motion-provenance` is on `main` and merged
into this branch. Follow the conventions found there.

**Files:** Create `crates/motion-cli/src/commands/bench.rs`, `crates/motion-cli/tests/bench.rs` (or a
module of its test binary). Modify the command enum, `crates/motion-cli/Cargo.toml`, `README.md` (one
row in "Commands").

**Interfaces:** Consumes `bench::{Plan, run, measures, GROUND_SEED}`, `settings::standard`, the
provenance functions. Produces the command
`motion bench --out <file> [--dolls 1,9,30] [--steps 600]`, run from the repo root like every path of
the contracts: it reads `bodies/human.body.ron`.

- [ ] **Step 1: Failing tests**, running the binary:
  - `bench_writes_a_results_file` (`// AC: MP-02.6`): `--steps 3`, default dolls, from the repo root
    into a temporary folder: exit 0; `results::load` accepts the file; six values, for 1, 9 and 30
    dolls; `physics` is `Rapier(standard())`; seeds `[7]`; no `question`.
  - `an_existing_file_is_not_overwritten`: exit not 0, the message names the file, its bytes unchanged.
  - `nonsense_is_refused_before_measuring`: `--dolls 0`, `--dolls 1,1`, `--steps 0`.
  - `outside_a_checkout_there_is_an_error`: in a temporary folder with a copy of `bodies/`: exit not
    0, a message, no panic, no file.
- [ ] **Step 2:** Run, fail. **Step 3:** Implement. Order: plan, `--out` does not exist, provenance,
  body, measure, write with `create_new`. A missing folder of `--out` is an error before measuring.
  **Step 4:** Pass; run `cargo run --release -p motion-cli -- bench --out <scratch>/b.json` once and put
  the numbers into the report. **Step 5:** Commit `feat(cli): add motion bench`.

### Task 11: Finish

- [ ] Fill `crates/motion-sim/README.md`: the modules, the loop of a caller in ten lines, what the
  world leaves to P08. Commit `docs(sim): describe the crate`.
- [ ] Final review loop, `cargo xtask gate`, `cargo xtask ac-trace --phase P02`, `docs/status.md`, PR.
- [ ] After the merge, a small PR `docs/p02-step-times` with `docs/results/doll-step-time.json`,
  written by a release build on a quiet machine from a clean checkout of `main` (spec §6.7).
