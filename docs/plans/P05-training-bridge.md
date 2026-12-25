# P05 Training Bridge Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Python steps many Rust environments with one call per step, in parallel, reproducibly from
a seed, through Gymnasium's vector interface.

**Architecture:** `motion-env` (Rust only) holds the trait `Environment` and the `Batch` with its
threads, seeds, restarts and checks. `motion-bridge` wraps a `Batch` as a PyO3 class and ships the
Python package `motion_bridge` with `BridgeVectorEnv`. `motion-bridge-standin` is a second module
with a synthetic task, for tests and the bench only.

**Tech Stack:** Rust 1.99.1, `pyo3` 0.30.1 (`abi3-py314`), `pyo3-build-config` 0.30.1, `numpy`
0.30.0, `rayon` 1.12, `sha2`, `thiserror`; maturin 1.17.0, uv 0.13.17, Python 3.14,
`gymnasium==1.4.0`, `numpy==2.5.5`, pytest.

**Spec:** `docs/specs/phases/P05-training-bridge.md` ("the spec" below; §n is its section n). Its §5
binds together with the task that names it.

## Files and areas this phase touches

- New: `crates/motion-env/**`, `crates/motion-bridge/**`, `crates/motion-bridge-standin/**`,
  `tests/bridge/**`
- Changed: `Cargo.toml` (`[workspace.dependencies]` only), `Cargo.lock`, `.gitignore`, `README.md`,
  `docs/status.md`
- Shared with P06: root `pyproject.toml`, `uv.lock`. P06 adds the workspace on its branch too:
  whoever merges second merges `pyproject.toml` by hand and runs `uv lock`.
- Used: `motion_formats::{layout, physics, results}`, `motion_provenance::collect`
- No protected path. If a task seems to need one, stop and report it.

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

**MP-05 Training bridge**
- MP-05.1 Python steps a batch of N environments with one call per step, following the P01
  observation and action layout; tests use a stand-in environment.
- MP-05.2 Reset, step, termination and truncation follow the Gymnasium vector-environment rules.
- MP-05.3 The batch steps in parallel on the CPU; a bench writes steps per second for 1 to the
  number of cores to a results file.
- MP-05.4 Seeds given from Python make episodes reproducible (G3).
- MP-05.5 The bridge builds and runs on Windows and macOS.

**Rules for every task**

- Test first; see it fail. A test that proves an AC has `// AC: MP-05.n` directly above `#[test]`, or
  `# AC: MP-05.n` directly above `def test_…` (also above its decorators).
- Library code: no `unsafe`, `unwrap`, `expect`, `panic!`, `print`, `allow`; public items
  documented; clippy pedantic is an error. Files below 400 lines, functions below 50.
- No `noqa`, `skip`, `xfail` or `#[ignore]`. No test has a limit on speed.
- Use the listed crates; no other dependency without a ruling. No OS assumptions in paths.
- Every crate inherits the package settings and `[lints] workspace = true`, and has a `README.md` and
  crate docs.
- Python: `from __future__ import annotations`, types on public functions, docstrings, ruff clean.
- Commits: `feat(bridge): …` (or `test`, `build`), at most 72 characters, footers `Refs: MP-05.n`,
  `Phase: P05`, `Co-Authored-By: Claude Code <noreply@anthropic.com>`. Never push.
- Before each commit: `cargo fmt --all`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo nextest run -p motion-env --locked`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`, and when Python or the
  bridge crates changed `uv run --locked ruff format --check`, `uv run --locked ruff check`,
  `uv run --locked pytest tests/bridge`.

## Review Focus

From spec §10, beyond the plain rules of §5; each is pinned by the named test.

1. A NaN in the observation of a step that also ends the episode: the batch fails and the number
   never reaches `final_obs` (Task 3, `a_nan_in_an_ending_step_is_a_failure`).
2. A failure inside the automatic restart names the new episode's seed and step 0 (Task 3,
   `a_failure_in_the_automatic_reset_names_the_new_episode`).
3. `reset()` without a seed after a failure works and goes on with later episodes (Task 3,
   `reset_after_a_failure_rebuilds_and_goes_on`; Task 6 in Python).
4. Two Python threads stepping one batch, and `close()` during a step: every call finishes or raises
   a clear error, no deadlock (Task 6, `test_two_threads_step_one_batch`).
5. A Rust edit that does not rebuild the extension because `cache-keys` misses the file (Task 1,
   `test_every_rust_input_is_in_the_cache_keys`).

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. The operating system's seed for a first `reset()` is drawn in Python (`secrets.randbits(64)`);
   `Batch::reset(None)` before any seed is an error. No crate for random numbers is needed.
2. `step` after a failure raises `EnvironmentFailed` again, with the first failure's text. A factory
   that fails is a `ValueError` in `make` (nearly always the config) and `EnvironmentFailed` in
   `reset`.
3. The step number in a failure counts from 1; 0 is the reset.
4. `True` as a seed or a count is a `ValueError`, a numpy integer is accepted.
5. The bridge copies the actions while it holds the GIL, so another Python thread can change its
   array during a step without harm.
6. Calls from several Python threads take turns on a lock that is only taken while the GIL is
   released.
7. Link arguments for the extensions come from a `build.rs` with
   `pyo3_build_config::add_extension_module_link_args()`: without it `cargo test --doc` does not
   link on macOS (probed).
8. The bench records `sys.orig_argv` as its command line: what `uv` was given before is not visible
   to the process.

---

### Task 1: The crates, the uv workspace and an empty module on every system

**Files:**
- Create: `crates/motion-env/{Cargo.toml,README.md,src/lib.rs}`
- Create: `crates/motion-bridge/{Cargo.toml,README.md,build.rs,pyproject.toml,src/lib.rs}`,
  `crates/motion-bridge/python/motion_bridge/{__init__.py,errors.py,py.typed}`
- Create: `crates/motion-bridge-standin/{Cargo.toml,README.md,build.rs,pyproject.toml,src/lib.rs}`,
  `crates/motion-bridge-standin/python/motion_bridge_standin/{__init__.py,py.typed}`
- Modify: `Cargo.toml`, `Cargo.lock`, `pyproject.toml`, `uv.lock`, `.gitignore`
- Test: `tests/bridge/test_package.py`

**Interfaces:**
- Produces: Rust libs `motion_env`, `motion_bridge_native`, `motion_bridge_standin_native`; Python
  modules `motion_bridge._native`, `motion_bridge_standin._native`;
  `motion_bridge.errors.EnvironmentFailed(RuntimeError)`, re-exported by `motion_bridge`.

A probe of this skeleton is in `.superpowers/p05-probe.patch`; take its manifests over.

- `motion-bridge`: `crate-type = ["cdylib", "rlib"]`; standin: `["cdylib"]`; both `test = false`,
  `doctest = false`, `[tool.maturin]` with `module-name = "<package>._native"` and
  `python-source = "python"`.
- Dependencies of `motion_bridge`: `gymnasium==1.4.0`, `numpy==2.5.5`. Of `motion_bridge_standin`:
  `motion-bridge` (workspace source). Both are in the root group `dev`, not in `dependencies`.
- `cache-keys` of both: `pyproject.toml`, `Cargo.toml`, `build.rs`, `../*/src/**/*.rs`,
  `../*/Cargo.toml`, `../../Cargo.toml`, `../../Cargo.lock`, `../../.cargo/config.toml`,
  `../../rust-toolchain.toml`.
- `.gitignore`: `*.so`, `*.pyd`, `*.dylib`, because maturin puts the extension beside the Python
  source.

- [ ] **Step 1: Write the failing tests** in `tests/bridge/test_package.py`:

```python
def test_both_extensions_load_side_by_side() -> None:
    names = [importlib.import_module(f"{package}._native").__name__ for package in PACKAGES]
    assert len(set(names)) == 2

def test_a_failed_environment_is_a_runtime_error() -> None:
    assert issubclass(motion_bridge.EnvironmentFailed, RuntimeError)

@pytest.mark.parametrize("crate", ["motion-bridge", "motion-bridge-standin"])
def test_every_rust_input_is_in_the_cache_keys(crate: str) -> None:
    # Reads the crate's pyproject.toml with tomllib and resolves its cache-keys with Path.glob from
    # the crate's folder. Every *.rs below crates/*/src, every crates/*/Cargo.toml, the root
    # Cargo.toml and Cargo.lock must be among the resolved files.
    assert inputs - covered == set()
```

- [ ] **Step 2:** `uv run pytest tests/bridge` fails: no module `motion_bridge`.
- [ ] **Step 3:** Write the crates with empty `#[pymodule] mod _native {}` modules.
- [ ] **Step 4:** Tests pass. Then prove the rebuild by hand: add an item to
  `crates/motion-env/src/lib.rs`, see uv print `Building motion-bridge` in the next
  `uv run --locked pytest tests/bridge`, and undo it. Report the output.
- [ ] **Step 5:** `cargo xtask gate --skip commit-msg,ac-trace` passes. Commit
  `build(bridge): crates and python packages of the bridge`.

The controller then pushes and opens a draft PR: Windows, macOS and Linux must build and load both
modules (spec §9, first risk) before Task 5 starts.

---

### Task 2: The trait, the seeds and the scaling

**Files:**
- Create: `crates/motion-env/src/{environment,seed,action}.rs`; modify `src/lib.rs`
- Test: unit tests beside the code

**Interfaces — produces:**

```rust
pub trait Environment: Send { /* exactly spec §5.1 */ }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome { Running, Terminated, Truncated }
pub type Factory = Box<dyn Fn(usize) -> Result<Box<dyn Environment>, EnvError> + Send + Sync>;

/// Why an environment could not be built, reset or stepped, as text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct EnvError(String);
impl EnvError { pub fn new(message: impl Into<String>) -> Self }

pub fn episode_seed(base_seed: u64, environment: u64, episode: u64) -> u64;

pub fn scale_action(layout: &Layout, output: &[f32], action: &mut [f32]) -> Result<(), ScaleError>;
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ScaleError {
    Output { expected: usize, found: usize },
    Action { expected: usize, found: usize },
}
```

The doc comments of the trait carry the promises of §5.1. A NaN output stays NaN; the doc says that
the caller checks it.

- [ ] **Step 1: Write the failing tests**

```rust
// AC: MP-05.4
fn episode_seeds_never_change()            // stored values, computed apart from this code with
    // python: int.from_bytes(hashlib.sha256(struct.pack("<3Q", b, i, e)).digest()[:8], "little")
    // for (0,0,0), (7,3,0), (7,3,1), (u64::MAX, 1023, 5)
fn base_environment_and_episode_all_matter() // swapping any two of (1, 2, 3) gives another seed
// AC: MP-05.1
fn the_ends_of_the_range_are_exact()       // low -0.3, high 0.7: -1 -> -0.3 and 1 -> 0.7, bit for bit
fn the_middle_and_values_beyond_the_range() // low -2, high 10: 0 -> 4, -5 -> -2, 1e30 -> 10, inf -> 10
fn every_component_uses_its_own_range()    // two terms, three components
fn a_wrong_length_is_an_error()            // both variants, with expected and found
```

- [ ] **Step 2:** They fail to compile. **Step 3:** Implement: clip to -1..1, `t = (x + 1) / 2`,
  `low * (1 - t) + high * t`. **Step 4:** They pass.
- [ ] **Step 5:** Commit `feat(bridge): environment trait, episode seeds and action scaling`.

---

### Task 3: The batch

**Files:**
- Create: `crates/motion-env/src/{error,shape,slot,batch}.rs`
- Test: `crates/motion-env/tests/{batch,failures,parallel}.rs`, `tests/support/mod.rs`

`shape` holds what every environment shares (layout, terms, physics, sizes) and its checks; `slot`
is one environment with its episode, and catches panics; `batch` spreads slots over the pool.

**Interfaces:**
- Consumes: Task 2.
- Produces:

```rust
pub fn default_threads() -> usize; // available_parallelism, 1 if unknown
pub struct Batch;
impl Batch {
    pub fn new(factory: Factory, num_envs: usize, threads: usize) -> Result<Self, BatchError>;
    pub fn reset(&mut self, seed: Option<u64>, observations: &mut [f32]) -> Result<(), BatchError>;
    /// Returns whether any episode ended.
    pub fn step(&mut self, actions: &[f32], out: StepOutput<'_>) -> Result<bool, BatchError>;
    pub fn layout(&self) -> &Layout;
    pub fn reward_terms(&self) -> &[String];
    pub fn physics(&self) -> Option<&PhysicsSettings>;
    pub fn num_envs(&self) -> usize;
    pub fn threads(&self) -> usize;
    pub fn base_seed(&self) -> Option<u64>;
}
/// Row by row, one row per environment.
pub struct StepOutput<'a> {
    pub observations: &'a mut [f32], pub reward_terms: &'a mut [f32], pub rewards: &'a mut [f64],
    pub terminated: &'a mut [bool], pub truncated: &'a mut [bool],
    pub final_observations: &'a mut [f32],
}
pub enum BatchError {
    NoEnvironments, NoThreads, TooLarge,
    Pool(rayon::ThreadPoolBuildError),
    Layout(FormatError), Physics(FormatError),
    NoRewardTerms, RewardTermName { index: usize }, // empty or double
    Mismatch { env: usize, what: &'static str },    // "layout", "reward terms", "physics settings"
    Build { env: usize, cause: Cause },
    Size { what: &'static str, expected: usize, found: usize },
    Action { env: usize, term: String, component: String }, // not finite
    NotReset, NoSeed,
    Failed(Failure),        // this call failed
    StillFailed(String),    // an earlier call failed; its text
}
pub struct Failure { pub env: usize, pub seed: u64, pub step: u64, pub cause: Cause }
pub enum Cause {
    Error(EnvError), Panic(String),
    Observation { term: String, component: String }, Reward { term: String }, // not finite
}
```

Rules that the types do not show:

- Each slot has a `next_episode: u64`. Every start of an episode uses and raises it, also one that
  fails. `reset(Some(s))` sets the base seed and all counters to 0.
- `reset` in the state failed builds every environment anew first and keeps the counters; if that
  fails, the batch stays failed.
- `step` checks sizes, state and actions before it steps anything. An error of these leaves the
  batch as it was.
- Per slot: scale, `step`, check observation and rewards, sum the terms in order as `f64`, and on an
  end copy the observation to the final row and start the next episode into the observation row. A
  new episode's observation is checked too.
- All slots finish; results are collected in index order and the first failure is returned.
- `catch_unwind` around `reset`, `step` and the factory. A panic's text is its `&str` or `String`
  payload, else `"no message"`.

- [ ] **Step 1: Write the failing tests.** `support` has `Counter`, an environment with observation
  `[low 16 bits of the seed, step, action]`, terms `alive` = 1 and `effort` = -action, and per
  environment a scripted `fn(env, resets_since_built, step) -> Script { Run, Terminate, Truncate,
  Error, Panic, NanObservation, NanReward, NanAndTerminate }`.

`batch.rs`:

```rust
// AC: MP-05.2
fn an_ended_episode_restarts_in_the_same_step()  // final row = last observation, row = seed of episode 1, step 0
fn an_episode_that_ends_in_every_step()          // terminate at step 1, 5 calls: 5 distinct seeds
fn all_environments_end_in_the_same_step()
fn termination_and_truncation_are_told_apart()   // env 0 terminates, env 1 truncates, env 2 runs
fn a_step_without_an_end_returns_false_and_leaves_the_final_rows()
fn step_before_reset_is_an_error()               // NotReset; reset(None) before a seed: NoSeed
fn rewards_are_the_sum_of_the_terms()
// AC: MP-05.4
fn the_same_seed_gives_the_same_bits()           // 1 and 8 threads, 200 steps, several episodes
fn an_episode_does_not_depend_on_the_number_of_environments() // env 3 of 4 and of 64
fn reset_without_a_seed_goes_on_with_the_next_episode()
fn reset_with_a_seed_starts_again()              // also 0 and u64::MAX
fn a_batch_refuses_what_it_cannot_run()          // one case per constructor variant of BatchError
fn a_wrong_size_leaves_the_batch_usable()
```

`failures.rs`:

```rust
// AC: MP-05.2
fn an_error_names_environment_seed_and_step()
fn a_panic_is_a_failure_and_not_a_panic()
fn a_nan_in_an_ending_step_is_a_failure()        // names term and component; final row stays 0
fn a_nan_reward_names_its_term()
fn a_failure_in_the_automatic_reset_names_the_new_episode() // episode_seed(base, env, 1), step 0
fn the_lowest_environment_is_reported()          // 2 and 5 fail; 20 runs with 8 threads
fn every_environment_finishes_before_an_error()  // a shared counter of finished steps equals N
fn step_after_a_failure_still_fails()            // StillFailed with the first text
fn reset_after_a_failure_rebuilds_and_goes_on()  // factory called N more times, episode counters kept
fn a_non_finite_action_steps_nothing()           // NaN and infinity; names env and component; usable after
```

`parallel.rs`:

```rust
// AC: MP-05.3
fn two_environments_step_at_the_same_time() // each sends to the other and waits with recv_timeout(30 s)
fn more_threads_than_environments()         // N = 1, 8 threads
```

- [ ] **Step 2:** They fail to compile. **Step 3:** Implement with a `rayon::ThreadPool` of the
  batch's own and `par_chunks_exact_mut` zipped over the slots. **Step 4:** They pass, 20 runs in a
  row for `failures` and `parallel` (`cargo nextest run -p motion-env --locked --stress-count 20`).
- [ ] **Step 5:** Commit `feat(bridge): batch with threads, seeds and restarts`.

---

### Task 4: The conformance check

**Files:**
- Create: `crates/motion-env/src/conformance.rs`; test `crates/motion-env/tests/conformance.rs`

**Interfaces — produces:** `pub fn check(factory: &Factory) -> Result<(), Violation>` and

```rust
pub enum Violation {
    Shape(BatchError),                     // refused by the checks a batch makes too
    Changed { what: &'static str },        // layout, terms or physics after an episode
    NotWritten { what: &'static str },     // "observation" or "rewards" kept the filler
    NotRepeated { how: &'static str, step: u64 }, // "after another episode", "on another thread", "in a fresh environment"
    Failed { step: u64, cause: Cause },
}
```

It plays episodes of at most 64 steps for the seeds 0, 1 and `u64::MAX`, with actions that sweep
each component's range in a fixed pattern, and compares observations, rewards (as bits) and
outcomes. `NotWritten`: the same step played with two different fillers in the buffers differs, or a
NaN filler is still there.

- [ ] **Step 1: Write the failing tests**: `a_good_environment_passes`, and one environment per broken
  promise, each expecting its variant: keeps a counter over resets; reads a thread-local; reads a
  global counter in the factory; changes its layout after a step; skips one observation element;
  skips a reward; panics in step 3; environments 0 and 1 with different terms.
- [ ] **Step 2–4:** Fail, implement (reuse `shape` and the panic guard of `slot`), pass.
- [ ] **Step 5:** Commit `feat(bridge): conformance check for environments`.

---

### Task 5: The Python class and the stand-in

**Files:**
- Create: `crates/motion-bridge/src/{batch,tasks,errors}.rs`,
  `crates/motion-bridge/python/motion_bridge/{vector_env.py,_native.pyi}`
- Create: `crates/motion-bridge-standin/src/{config,environment}.rs`,
  `crates/motion-bridge-standin/python/motion_bridge_standin/_native.pyi`
- Modify: both `src/lib.rs` and `__init__.py`
- Test: `tests/bridge/{standin_model.py,test_step.py,test_restart.py,test_conformance.py}`

**Interfaces:**
- Consumes: Tasks 1 to 4.
- Produces, Rust (`motion_bridge_native`):

```rust
pub struct Task { pub name: &'static str, pub factory: fn(config: &str) -> Result<Factory, EnvError> }
pub const TASKS: &[Task] = &[];  // tasks.rs: one line per shipped task, from P09 on
pub fn make_batch(tasks: &[Task], task: &str, num_envs: usize, config: &str, threads: Option<usize>)
    -> PyResult<NativeBatch>;
#[pyclass(frozen)] pub struct NativeBatch; // Mutex<Option<Batch>>
// Python methods: reset(seed: int | None) -> obs
//   step(actions) -> (obs, rewards, terminations, truncations, reward_terms, final_obs, any_ended)
//   close(); getters: num_envs, threads, base_seed, layout_json, physics_json, reward_terms,
//   observation_size, action_size
```

- Produces, Python:

```python
# motion_bridge
def make(task: str, num_envs: int, config: str = "", threads: int | None = None) -> BridgeVectorEnv
class BridgeVectorEnv(gymnasium.vector.VectorEnv):
    def __init__(self, native: NativeBatch) -> None
# motion_bridge_standin
def make(task: str, num_envs: int, config: str = "{}", threads: int | None = None) -> BridgeVectorEnv
_native.check_conformance(config: str) -> None  # raises RuntimeError with the violation
```

  Names, types, spaces, infos and attributes are those of spec §5.4. The arrays are made in Rust and
  returned; the wrapper adds only `infos`. Layout and physics texts come from `layout::save` and
  `PhysicsSettings::to_json`.

The stand-in, task name `standin`, layout `standin` version 1, every description starting with
"Synthetic":

| Vector | Terms |
|---|---|
| observations (7) | `seed` size 4, unit `1`: the seed's 16-bit parts, lowest first; `step` size 1, unit `1`; `action` size 2, unit `N`: the action received, 0 after a reset |
| actions (2) | `push` size 2, unit `N`, low `[-2, 0]`, high `[2, 10]` |
| reward terms | `alive` = 1; `effort` = -0.125 · (\|a0\| + \|a1\|) |

`config` is JSON, unknown keys refused: `terminate_after` and `truncate_after` (absent, a number for
all, or a list with one number or `null` per environment), `work` (iterations per step, default 0),
`faults` (a list of `{"env", "step", "kind", "reset"?}`; `kind` is `error`, `panic`,
`nan_observation` or `nan_reward`; `step` 0 is the reset; `reset` is the number of resets since the
environment was built, absent means every one). If both ends fall together it is `Terminated`.

- [ ] **Step 1: Write the failing tests.** `standin_model.py` computes the expected numbers in Python
  alone: `episode_seed` with `hashlib`, `observation(seed, step, action)`, `reward(action)`.

`test_step.py`:

```python
# AC: MP-05.1
def test_one_call_steps_every_environment()  # N = 5, 3 steps, every number of obs, rewards, reward_terms
def test_actions_are_clipped_and_scaled()    # -1, 0, 1, -7, 7 -> low, middle, high, low, high
def test_spaces_and_attributes_follow_the_layout()  # json.loads(layout_json) against the spaces, dtypes, batched shapes
def test_arrays_of_earlier_steps_never_change()     # copies equal after 10 steps; np.shares_memory false for every pair
@pytest.mark.parametrize  # Fortran order, a stride, read-only, N = 1
def test_any_memory_layout_of_actions_is_accepted()
def test_the_shipped_module_has_no_task_yet()  # make("standing", 1): ValueError that says there are none
def test_an_unknown_task_lists_the_known_ones()  # stand-in: message has "standin"
# AC: MP-05.5
def test_the_bridge_builds_resets_and_steps_here()
```

`test_restart.py`:

```python
# AC: MP-05.2
def test_an_ended_episode_restarts_in_the_same_step()  # obs, final_obs, _final_obs, flags
def test_termination_and_truncation_in_different_environments()
def test_a_step_without_an_end_has_no_final_obs()      # neither key; reward_terms and _reward_terms there
def test_reset_has_no_reward_terms()
def test_an_episode_that_ends_in_its_first_step_every_time()
def test_step_before_reset_raises_reset_needed()
def test_the_autoreset_mode_is_same_step()
def test_record_episode_statistics_counts_returns_and_lengths()  # gymnasium.wrappers.vector, 3 episodes
```

`test_conformance.py`: `# AC: MP-05.4` `test_the_stand_in_keeps_the_promises_of_an_environment` for
configs without an end, with a termination and with a truncation.

- [ ] **Step 2:** They fail. **Step 3:** Implement. Copy the actions with the GIL held; make the output
  arrays; `py.detach` around locking and stepping; take the array by reference
  (`&Bound<'py, PyArray2<f32>>`), because clippy refuses it by value. **Step 4:** They pass.
- [ ] **Step 5:** Commit `feat(bridge): gymnasium vector environment and stand-in task`.

---

### Task 6: Errors, seeds and closing in Python

**Files:**
- Modify: `crates/motion-bridge/src/errors.rs`, `python/motion_bridge/vector_env.py`
- Create: `crates/motion-bridge/python/motion_bridge/arguments.py` (checks of seeds, counts, actions)
- Test: `tests/bridge/{test_errors.py,test_seeds.py,test_close.py}`

**Interfaces:** no new names; the behaviour of spec §5.3 and §5.6, with decisions 1 to 6 above.

- [ ] **Step 1: Write the failing tests**

`test_errors.py`:

```python
def test_actions_that_are_refused(actions, error)  # list, None and an object with __array__ (as a tensor has): TypeError; float64, int32, ">f4": TypeError; [N], [N, 3], [0, 2]: ValueError
def test_a_non_finite_action_names_environment_and_component()  # NaN, inf; next step gives what an untouched batch gives
@pytest.mark.parametrize("kind", ["error", "panic", "nan_observation", "nan_reward"])
def test_a_failed_environment_names_itself(kind)  # caught by `except Exception`; env, seed, step, term in the text
def test_two_failures_in_one_step_report_the_lowest_environment()
def test_a_failure_in_the_automatic_reset()
def test_step_fails_until_the_next_reset()
def test_reset_after_a_failure(seed)               # None and 5; observation is the expected one
def test_a_bad_config_is_a_value_error()           # no JSON, unknown key, list of the wrong length
def test_counts_that_are_refused()                 # num_envs and threads: 0, -1, True, 1.5 -> ValueError
def test_options_are_refused()                     # {"reset_mask": …} ValueError; None and {} fine
def test_both_modules_raise_the_same_class()       # the type of the caught error is motion_bridge.EnvironmentFailed
```

`test_seeds.py`:

```python
# AC: MP-05.4
def test_the_same_seed_gives_the_same_bits(threads)   # 1 and 8; 60 steps over several episodes; every array with tobytes()
def test_an_environment_has_the_same_episodes_in_a_larger_batch()
def test_another_seed_gives_other_episodes()
def test_reset_without_a_seed_goes_on()
def test_a_first_reset_without_a_seed_draws_one()     # base_seed set; two batches differ; reset(seed=base_seed) repeats
def test_seeds_at_the_ends()                          # 0, 2**64 - 1, np.uint64(3), np.int32(3)
def test_seeds_that_are_refused()                     # -1, 2**64, True, 1.0, "1" ValueError; [1, 2], (1,), np.array([1]) TypeError; base_seed unchanged
```

`test_close.py`:

```python
def test_close_twice_and_before_the_first_reset()
def test_every_call_after_close_raises_closed_environment_error()  # reset and step
def test_a_batch_that_is_only_dropped()               # del and gc.collect, then a new batch steps
def test_two_threads_step_one_batch()                 # 2 threads, 200 steps each, join(timeout=60); the step counters add up to 400
def test_close_while_another_thread_steps()           # the stepping thread ends with ClosedEnvironmentError; join(timeout=60)
```

- [ ] **Step 2–4:** Fail, implement, pass. The native class raises `ClosedEnvironmentError` itself
  when its `Option` is empty, because `close` can come between the wrapper's check and the call.
- [ ] **Step 5:** Commit `feat(bridge): errors, seeds and closing seen from python`.

---

### Task 7: The bench

**Files:**
- Create: `crates/motion-bridge-standin/src/bench.rs`, `tests/bridge/bench.py`
- Test: `tests/bridge/test_bench.py`
- Modify: `crates/motion-bridge-standin/{Cargo.toml,src/lib.rs,python/motion_bridge_standin/_native.pyi}`,
  the READMEs of the three crates, root `README.md` (the bench among the commands)

**Interfaces:**
- Consumes: `motion_provenance::collect(args, repo: &Path) -> Result<Provenance, ProvenanceError>`,
  `motion_formats::results`.
- Produces: `_native.write_bench(out: str, args: list[str], repo: str, seed: int, num_envs: int,
  steps_per_second: list[tuple[int, float]]) -> None`; `bench.main(argv: list[str] | None = None) -> None`.

`bench.py` takes `--out` (required), `--num-envs` (1024), `--steps` (200), `--max-threads` (all, from
`threads` of a default batch). For each thread count it makes a batch, resets with seed 0, steps 10
times to warm up and times the rest with `time.perf_counter`. Values: `steps_per_second`, unit
`1/s`, conditions `threads` and `num_envs`. Physics `not_used`, reason
"a stand-in environment was stepped, no Rapier world". No `question`. `write_bench` validates with
`results::save` before it writes and creates the folder.

`WORK` in `bench.py` is a fixed number of iterations of the stand-in's loop, about 0.1 ms on the
machine it was chosen on; a comment says so. The loop passes its result through
`std::hint::black_box`.

- [ ] **Step 1: Write the failing tests**

```python
# AC: MP-05.3
def test_the_bench_writes_a_valid_results_file(tmp_path)  # main with 4 envs, 5 steps, 2 threads; the keys, 2 values, threads 1 and 2; "bench.py" in the command
def test_the_bench_covers_one_to_all_threads()            # thread_counts(None) == list(range(1, n + 1))
def test_a_value_that_is_not_finite_is_refused(tmp_path)  # write_bench with inf raises ValueError, no file
```

- [ ] **Step 2–4:** Fail, implement, pass. Run the real bench once into the scratch folder, report its
  numbers, and check the file with `motion_formats::results::load` (the validator ran in `save`).
- [ ] **Step 5:** Commit `feat(bridge): bench of steps per second by threads`.

---

### After the tasks (controller)

1. Final review loop (`CLAUDE.md`), then `cargo xtask gate` and `cargo xtask ac-trace --phase P05`.
2. `docs/status.md`: `pr-open`; under "Needs Jann" the Windows run of the gate and of
   `uv run python tests/bridge/bench.py --out docs/results/bridge-windows.json`.
3. The PR leaves draft. It touches no protected path, so auto-merge goes on.
4. After the merge: the macOS results from a clean `main` go into the small `docs/` PR that sets
   P05 to `done`, so their commit exists on `main`.
