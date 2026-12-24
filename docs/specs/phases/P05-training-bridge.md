# P05 · Training bridge — phase spec

Status: accepted when Jann merges this file · 24 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P05
Decision: `docs/decisions/0010-in-process-training-bridge.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming, or a proposal he confirmed there.
**(P06)** is agreed with the P06 session, subject to Jann. **(call)** is a choice of this spec that
he has not discussed; correct it in the review.

## 1. Goal

Python steps many Rust environments with one call, fast enough that training on the CPU is
practical, and reproducibly from a seed. P09's tasks and P02's world plug in later through one Rust
trait; P06's trainer uses the result through Gymnasium's vector interface and nothing else.

**Not in this phase:** Rapier, tasks, rewards, randomisation, real layouts, training, observation
normalisation, recording (§5.8), GPU transfer, asynchronous stepping.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-05 Training bridge**
- MP-05.1 Python steps a batch of N environments with one call per step, following the P01
  observation and action layout; tests use a stand-in environment.
- MP-05.2 Reset, step, termination and truncation follow the Gymnasium vector-environment rules.
- MP-05.3 The batch steps in parallel on the CPU; a bench writes steps per second for 1 to the
  number of cores to a results file.
- MP-05.4 Seeds given from Python make episodes reproducible (G3).
- MP-05.5 The bridge builds and runs on Windows and macOS.

## 3. State of the art

Checked on 24 Dec 2026. "Probed" means on macOS (Apple M1 Pro) with Rust 1.99.1, Python 3.14.4 and
uv 0.13.17; "looked up" means registries and documentation only.

| Part | Candidates | Finding | Choice |
|---|---|---|---|
| Rust ↔ Python | [PyO3](https://crates.io/crates/pyo3) 0.30.1 (MIT/Apache, Oct 2026); nanobind 3.1.0 | Probed: PyO3 compiles under `unsafe_code = "forbid"` with a class, a module and the GIL released. nanobind is for C++ | PyO3 |
| Arrays | [`numpy`](https://github.com/PyO3/rust-numpy) crate 0.30.0 (BSD-2, Oct 2026) | Probed: safe slices into numpy arrays, usable while the GIL is released; a `float64` array is refused with a `TypeError` | `numpy` crate |
| Parallel stepping | [`rayon`](https://crates.io/crates/rayon) 1.12.0 (MIT/Apache) | Probed with a pool of its own per batch | rayon |
| Python build | [maturin](https://www.maturin.rs/) 1.17.0 (MIT/Apache, Dec 2026); setuptools-rust 1.14.0 | Probed in a uv workspace: `uv run --locked pytest` builds the extension itself, and again after a Rust edit when the Rust files are in [`tool.uv.cache-keys`](https://docs.astral.sh/uv/concepts/cache). 24 s cold, 2.5 s after an edit | maturin |
| Interface | [Gymnasium](https://gymnasium.farama.org/api/vector/) 1.4.0 (MIT, Oct 2026) | Installs on Python 3.14 with numpy 2.5.5 (probed). Three [autoreset modes](https://farama.org/Vector-Autoreset-Mode): next step (default), same step, disabled | Gymnasium `VectorEnv` |
| The whole batch | [EnvPool](https://github.com/sail-sg/envpool) 1.3.0; [PufferLib](https://arxiv.org/abs/2406.12905) 3.0.0 | Looked up. EnvPool brings its own C++ environments. PufferLib on PyPI requires `numpy<2.0` and `gymnasium<=0.29.1`, and is for C environments | Own batch |
| The same in Rust | [operant](https://github.com/galenoshea/operant), [rlox](https://pypi.org/project/rlox/), [thrust-rl](https://docs.rs/crate/thrust-rl/0.3.0) | Looked up, not probed. Same design as ours (Rust core, rayon, PyO3), as small young projects built around their own environments or trainers | Own batch |

**Are we rebuilding something that exists?** The binding, the arrays, the thread pool, the build and
the interface are existing tools. The batch loop, with its seeds, restarts and checks, is ours,
because nothing found steps an environment of ours without bringing its own trainer or environments.
**Is the plan still the state of the art?** Yes for CPU physics: a compiled batch, one call per
step and arrays without copies between the languages is what EnvPool and PufferLib do.

**Cost of a call.** Probed with 200 numbers per environment and next to no work: 12 µs for 64
environments on one thread, 33 µs for 1024 on 4 threads, 362 µs for 4096 on 8 threads. Physics
costs about 0.09 ms per doll and step (`docs/research.md`, another machine), so roughly 12 ms for
1024 dolls on 8 cores. The bridge is not the bottleneck; this spec therefore prefers safe over fast.

## 4. Architecture

### 4.1 Options and choices

| Question | Options | Choice |
|---|---|---|
| Who owns a batch's memory | **A** new numpy arrays each step, filled by Rust, owned by Python · **B** one set reused: a trainer that forgets to copy trains on wrong data without an error · **C** the trainer's own rollout buffers: fewest copies, but outside Gymnasium's interface and tied to P06 | **A (Jann)** |
| How they talk | A direct call into an extension module · a Rust process with shared memory: survives a crash, but needs `unsafe`, which G5 forbids · Rust runs the loop and embeds Python: P06 is hard to build and test alone | Direct call **(Jann)** |
| What a task implements | **1** one environment; the bridge runs N · **2** a whole batch: every task repeats threads, seeds and restarts · **3** physics and task as separate parts: fixes the line between P02 and P09 before either exists | **1 (Jann)** |
| How a task reaches Python | **1** one module with a list of tasks · **2** a module per task crate: every task crate carries Python packaging | **1 (Jann)** |
| Restart of finished episodes | Same step · next step: a wasted step that the trainer must mask · disabled: the trainer restarts | Same step **(P06)** |
| Scaling of actions | In Rust · in the trainer | Rust, so that inference in Rust uses the same function **(P06)** |

### 4.2 Parts

```text
crates/motion-env/             Rust, knows neither Python nor Rapier
  Environment, Outcome         what a task implements
  Batch                        N environments, thread pool, seeds, restarts, checks
  scale_action                 -1..1 to low..high of the layout
crates/motion-bridge/          PyO3 on top, and the Python package motion_bridge
  src/                         the class that owns a Batch; the list of tasks
  python/motion_bridge/        BridgeVectorEnv (Gymnasium VectorEnv), make()
  pyproject.toml               maturin
crates/motion-bridge-standin/  test only: the stand-in task as a module of its own
tests/bridge/                  pytest, and the bench
```

- `motion-env` depends on `motion-formats` and `rayon`. Everything that can be tested without Python
  lives here.
- `motion-bridge` is `cdylib` and `rlib` with `test = false` and `doctest = false`: a Rust test
  binary of a PyO3 crate would have to link Python. Its behaviour is tested from Python.
- `motion-bridge-standin` depends on the `rlib` and registers the stand-in through the same function
  as the real module. It is in uv's `dev` group and nothing shipped depends on it, so the stand-in
  stays out of shipped code (umbrella §3). Probed: both modules load side by side, and both rebuild
  after an edit of a shared crate when it is in their `cache-keys`.
- Both modules are Rust extensions with their own copy of the native batch class. What must be one
  thing therefore lives in Python, in `motion_bridge`: `BridgeVectorEnv`, which takes a native batch
  from either module, and the exception `EnvironmentFailed`, which Rust imports with PyO3's
  `import_exception!` (probed: both modules raise the same class).
- `motion_bridge.make` knows the shipped tasks, and its list is empty until P09.
  `motion_bridge_standin.make` has the same signature and returns the same `BridgeVectorEnv`; the
  tests and the bench use it.

### 4.3 One step

```text
Python: step(actions [N, act] float32)
  check shape, type, finite                      -> ValueError / TypeError, nothing stepped
  allocate new arrays; release the GIL
  Rust, in parallel, for each environment:
    clip and scale the action
    environment.step -> observation, reward terms, outcome
    check that observation and rewards are finite
    ended?  copy the observation to final_obs, reset with the next episode seed
  take the GIL; hand the arrays over; keep nothing
```

## 5. Design

### 5.1 The environment trait **(Jann)**

```rust
pub trait Environment: Send {
    fn layout(&self) -> &Layout;
    fn reward_terms(&self) -> &[String];
    fn physics(&self) -> Option<&PhysicsSettings>;
    fn reset(&mut self, seed: u64, observation: &mut [f32]) -> Result<(), EnvError>;
    fn step(&mut self, action: &[f32], observation: &mut [f32], rewards: &mut [f32])
        -> Result<Outcome, EnvError>;
}
pub enum Outcome { Running, Terminated, Truncated }
pub type Factory = Box<dyn Fn(usize) -> Result<Box<dyn Environment>, EnvError> + Send + Sync>;
```

`physics` is added to the sketch Jann saw **(call)**: P01 lets the bridge hand the settings to
Python. `None` means that no Rapier world takes part.

What an implementation promises:

- `reset(seed)` alone determines the episode: nothing of an earlier episode, no other source of
  randomness, no clock, no thread-local or global state. The environment makes its own generator
  from the seed.
- It is moved between threads, but only one thread uses it at a time.
- `action` is in the units of the layout, already clipped and scaled. The content of
  `observation` and `rewards` before the call has no meaning; the environment writes every element.
- `layout`, `reward_terms` and `physics` never change, and are equal for every environment of a
  factory.
- The environment decides when an episode ends. `Terminated` is an end inside the task, such as a
  fall; `Truncated` is an end from outside, such as the time limit. If both hold, it is
  `Terminated`.

`motion_env::conformance::check(factory)` tests these promises as far as they can be seen: equal
bits for the same seed, also after another episode, on another thread, and in a fresh environment.
P09 calls it for every task **(call)**.

### 5.2 The batch

- `Batch::new(factory, num_envs, threads)` builds the environments and its own rayon pool. It
  refuses 0 environments, 0 threads, an invalid layout, reward terms that are empty, unnamed or
  double, and environments that differ in layout, terms or physics.
- The default number of threads is one per core **(Jann)**, read as logical processors
  (`std::thread::available_parallelism`) **(call)**. The bench goes up to the same number, which on
  a processor with two threads per core is twice the number of physical cores.
- Every environment finishes its step before an error is reported, so the result does not depend on
  timing. With several errors, the lowest environment index is reported.

### 5.3 Seeds (MP-05.4)

- The seed of an episode is the first 8 bytes, little-endian, of SHA-256 over `base seed`,
  `environment index` and `episode index`, each as a little-endian `u64`. `sha2` is already in the
  workspace, and the value can never change with a version of a random-number crate **(call)**.
- So an episode depends neither on the number of threads nor on the number of environments:
  environment 3 has the same first episode in a batch of 4 and of 1024.
- `reset(seed=s)` sets the base seed and starts at episode 0. `reset()` keeps the base seed and goes
  on with the next episode of each environment. A first `reset()` without a seed draws one from the
  operating system. `env.base_seed` says which seed is in use, for the run's log.
- `seed` is a whole number from 0 to 2^64 − 1; anything else is a `ValueError`. A list of seeds,
  which Gymnasium's type hints allow for some environments, is refused with a `TypeError`.
- Given the same build, machine, base seed and actions, every array is equal bit for bit.

### 5.4 What Python sees (MP-05.1, MP-05.2)

```python
env = motion_bridge.make("standing", num_envs=1024, config="…", threads=None)
obs, infos = env.reset(seed=7)
obs, rewards, terminations, truncations, infos = env.step(actions)
```

| Name | Type | Content |
|---|---|---|
| `obs` | float32 `[N, obs]` | the layout's observations, before normalisation; for an ended episode, the first observation of the next one |
| `rewards` | float64 `[N]` | the sum of the terms, in order |
| `terminations`, `truncations` | bool `[N]` | never both |
| `infos["reward_terms"]` | float32 `[N, terms]` | the terms of this step, also for ended episodes |
| `infos["final_obs"]` | float32 `[N, obs]` | the last observation of ended episodes; rows outside the mask have no meaning **(P06)** |
| `infos["_final_obs"]`, `infos["_reward_terms"]` | bool `[N]` | Gymnasium's masks |

- `final_obs` and its mask are missing in a step in which no episode ended, as in Gymnasium's own
  `SyncVectorEnv`. `reward_terms` is there after every step and not after `reset`.
- Two differences from `SyncVectorEnv`, both on purpose: `final_obs` is one float array and not an
  object array, and `reward_terms` is not moved into `final_info`, which we do not send.
- `metadata["autoreset_mode"]` is `AutoresetMode.SAME_STEP`. `single_observation_space` is an
  unbounded `Box`, `single_action_space` is `Box(-1, 1)`, both float32; the batched spaces come from
  Gymnasium's `batch_space`.
- Attributes: `layout_json: str`, `physics_json: str | None`, `reward_terms: tuple[str, ...]`,
  `base_seed: int | None`, `threads: int`. The two JSON texts are those of `layout::save` and
  `PhysicsSettings::to_json`; Python stores them and never interprets the physics **(P06)**.
- `options` other than `None` or `{}` is a `ValueError`: same-step restarts need no `reset_mask`.
- `close()` drops the environments and the pool, and may be called twice.
- `config` is a text that only the task reads; the bridge passes it on. An unknown task name is a
  `ValueError` that lists the known ones, or says that there are none.

### 5.5 Actions

`scale_action(layout, output, action)` clips each number to −1..1 and maps it to `low..high` as
`low·(1−t) + high·t` with `t = (output+1)/2`, so −1 and 1 give exactly `low` and `high`. It is
public: Rust inference (P06, P09) uses it and no version of its own.

### 5.6 Errors

| Cause | Python sees | The batch afterwards |
|---|---|---|
| `actions` is no numpy array, or has the wrong shape or type; a non-finite action | `ValueError` or `TypeError`, with the first environment and component | unchanged, usable |
| `step` before `reset` | `gymnasium.error.ResetNeeded` | unchanged |
| Any call after `close` | `gymnasium.error.ClosedEnvironmentError` | closed |
| An environment returns an error, panics, or gives a non-finite observation or reward | `motion_bridge.EnvironmentFailed` (a `RuntimeError`) with environment index, episode seed, step in the episode and, for a number, the name of the term and component | failed: `step` raises until the next `reset` |

- A panic is caught per environment (`catch_unwind`), because PyO3 would otherwise raise a
  `PanicException`, which `except Exception` does not catch.
- `reset` after a failure builds every environment anew from the factory: after a panic the state of
  the old one is unknown.
- Any memory order and stride is accepted (the wrapper copies with `np.ascontiguousarray` where
  needed). The element type is never converted.

P02's world reports a state that is not finite in its step and not as an error. A task (P09) must
check for it and end the episode as `Terminated` with a finite observation and finite rewards.
Otherwise the batch fails and a long run stops; no such number ever reaches the trainer.

### 5.7 The stand-in and the bench (MP-05.3)

The stand-in task has a small layout of its own, marked synthetic. Its observation holds a value
made from the seed, the step in the episode and the action it received, so a test can compute every
number expected in Python. Its `config` (JSON) sets the steps until termination and truncation, per
environment, a fixed amount of work per step, and faults for tests: an error, a panic or a NaN at a
given step.

The bench is `uv run python tests/bridge/bench.py --out docs/results/bridge-<os>.json`:

- It steps 1024 stand-ins with 1, 2, … up to all cores as threads, and writes `steps_per_second`
  (environment steps) with the conditions `threads` and `num_envs`.
- The work per step is a fixed number of iterations, about 0.1 ms, and not a wait on the clock,
  which would scale better than real work does.
- `physics` is `not_used` with the reason that a stand-in was stepped. The numbers show how the
  bridge scales, not how fast training will be; R2 records that.
- The stand-in module offers the bench one function that builds the results file in Rust, validates
  it with `motion_formats::results` and writes it.
- Command line, commit, `dirty` and machine come from `crates/motion-provenance`, which the first
  build session of P02, P03, P04, P05 or P07 to start creates in a small PR, by default P02
  **(P02)**. If it does not exist yet, message those sessions before creating it. That same function
  uses it.
- A test runs it with few steps into a temporary folder and validates the file. No test has a limit
  on speed, because runners are shared.

### 5.8 No recording through the bridge **(Jann)**

No criterion asks for it. Evaluation runs one environment in Rust and records it with P04's
recorder. The cost: an episode from the middle of a training run cannot be recorded. If that is
needed later, the trait gains a method with a default body, which breaks no task.

### 5.9 The Python project **(P06)**

- One uv workspace with one `uv.lock` at the root. The root stays a virtual project
  (`package = false`) with the ruff and pytest settings and the `dev` group.
- P05 owns `crates/motion-bridge/`, `crates/motion-bridge-standin/` and `tests/bridge/`; P06 owns
  `python/motion_trainer/` and `tests/trainer/`. Neither edits the other's folders.
- `motion_bridge` depends on numpy and gymnasium only. The trainer never imports it and takes any
  `VectorEnv`.
- Whoever builds first adds `[tool.uv.workspace]`. The second merges `pyproject.toml` by hand and
  runs `uv lock`; `uv.lock` is never merged by hand.
- P06 adds two groups that exclude each other, `cpu` (in `default-groups`, next to `dev`) and `cuda`,
  each with its own build of PyTorch. P05 keeps `default-groups` as it finds it.
- PyO3 is built with `abi3-py314`.

## 6. The gate PR that comes first

Today `python` runs only when Python files change (MP-00.7), so a Rust change that breaks the bridge
would show only on `main`. Jann chose: **`python` runs for every pull request that touches code**.

| Option | Why not |
|---|---|
| A list of Rust paths that trigger it | must grow with P02 and P09; a forgotten entry brings the gap back silently |
| Rust-side tests only | cannot see arrays, `infos` and Gymnasium's rules |

The build session opens this as its first act, as a PR of its own (`(gate)`), which waits for Jann.
The plan can be written meanwhile; the build needs it merged. It changes:

1. `docs/specs/00-umbrella.md`: MP-00.7 ends with "and reports "not needed" when the PR changes no
   code." The rest of the criterion stays.
2. `docs/gate.md` §1: the row "No Python path" goes. `python` runs when `clippy` runs.
3. `xtask` and `gate/code-paths.toml`: the list `python` goes, and the scope follows §1. The tests
   of MP-00.7 change with it.
4. `.github/workflows/ci.yml`: the job `python` gets the Rust toolchain and a build cache
   (`cache-key: python`) when the check is needed.
5. `.cargo/config.toml`: `[env]` with `PYO3_NO_PYTHON = "1"` and `PYO3_BUILD_EXTENSION_MODULE =
   "1"`. Without them, `cargo clippy --workspace` fails wherever the `python3` on the path is older
   than 3.14. Probed with them: clippy, nextest, doc, doc tests and the build through uv work, and
   `cargo check` for the Windows target passes.

This also answers the same question for configs, fixtures and layouts, which count as code.
The job stays small because P06's default group holds the CPU build of PyTorch (§5.9).

## 7. How each criterion is proven

| AC | Tests |
|---|---|
| MP-05.1 | Python: `motion_bridge_standin.make`, one `step` call for N environments; every number of the observation is the expected one; −1, 0, 1 and values beyond arrive as `low`, middle and `high`; sizes and spaces equal the layout; arrays of earlier steps never change and share no memory with later ones |
| MP-05.2 | Python: same-step restart, `final_obs` and masks for termination, truncation, both in different environments, and neither; `ResetNeeded`, `ClosedEnvironmentError`; Gymnasium's `RecordEpisodeStatistics` wrapper gives the right returns and lengths. Rust: the batch's outcomes and failures |
| MP-05.3 | Rust: two environments that wait for each other finish with two threads (with a time-out). Python: the bench writes a valid file |
| MP-05.4 | Python and Rust: equal bits for the same seed over several episodes, with 1 and with many threads, and for another N; other seeds differ; `episode_seed` against stored values |
| MP-05.5 | The tests of `tests/bridge/` run in the workflow `platforms` on Windows and macOS; one of them builds, resets and steps on whatever system it runs on and carries the tag |

## 8. Interfaces for other phases

| Phase | Uses |
|---|---|
| P02 | nothing of P05. Its `World` is `Send` and has no global state. An episode builds a new one, which P02 measured at 0.02 to 0.15 ms, about one step |
| P04 | nothing; `Environment` is `Send`, as is its recorder; reward terms are named, as `episode::Step` needs |
| P06 | Gymnasium's `VectorEnv` as in §5.4, `scale_action` for Rust inference |
| P09, P10, P12 | implement `Environment`, a constructor from a config text, and one line in the list of tasks in `crates/motion-bridge/src/tasks.rs`; call `conformance::check` |

**Contracts used:** layout, physics settings, results, as written. No contract change is needed.

## 9. Risks

| Risk | Handling |
|---|---|
| Linking the extension on Windows was not probed, only `cargo check` for the target | First task of the build: an empty module through CI on all three systems |
| The curriculum of P10 (MP-10.2) needs to change settings during a run | Left to P10. Each environment can raise its own difficulty by its own success; if the trainer must do it, `reset(options=…)` is free for that |
| `python` becomes the slowest job once Rapier and PyTorch are in it | It has its own build cache; the aim of 15 minutes stands and the job is watched |
| rayon and PyTorch both want every core | The trainer steps and learns in turn, so they do not overlap; both numbers can be set |
| Efficiency cores make the curve flat above the performance cores (macOS) | The bench reports what it measures; Windows decides |

## 10. Review Focus

- An episode that ends in its very first step; all N ending in the same step; an environment that
  ends in every step.
- A NaN in the observation of a step that also ends the episode; a failure inside the automatic
  reset; two environments failing in the same step.
- `reset()` after a failure, with and without a seed; `reset(seed=0)`; seed 2^64 − 1; `True`, a
  numpy integer and a negative number as the seed.
- Actions that are `float64`, Fortran-ordered, a slice with a stride, of shape `[N]`, empty,
  read-only or NaN; a PyTorch tensor passed by mistake.
- N = 1; more threads than environments; two Python threads stepping one batch.
- `close()` during garbage collection, twice, and before the first reset.
- A Rust edit in `motion-env` or `motion-formats` that does not rebuild the extension, because
  `cache-keys` misses it.

## 11. Left to the plan

The split into files and tasks; the exact messages; how rayon divides the environments; the size of
the stand-in's layout.
