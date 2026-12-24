# P06 PPO Trainer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a trainer that trains a policy with PPO on any Gymnasium vector environment from a TOML
config, leaves resumable checkpoints, and a Rust crate that plays them.

**Architecture:** rsl_rl's PPO, networks and storage inside our own loop. Python package
`motion_trainer` with one module per job; only `ppo.py` imports rsl_rl. A run is a chain of segments
that all start from a seed derived from run seed and iteration. Python and Rust meet in checkpoint
folders, which the crate `motion-policy` loads with `tract`.

**Tech Stack:** Python 3.14, uv 0.13.17, `torch==2.16.0`, `rsl-rl-lib==6.1.0`, `gymnasium==1.4.0`,
TensorBoard 2.22.0; Rust 1.99.1, `tract-onnx =0.23.12`, `motion-formats`, `thiserror`.

**Spec:** `docs/specs/phases/P06-ppo-trainer.md` (called "the spec" below; §n means its section n).

## Files and areas this phase touches

- New: `python/motion_trainer/**`, `tests/trainer/**`, `crates/motion-policy/**`
- Shared with P05: root `pyproject.toml`, `uv.lock` (P06 builds first, so it adds the workspace)
- Changed: `Cargo.toml` (`[workspace.dependencies]` only), `Cargo.lock`, `.gitattributes`,
  `docs/status.md`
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

**MP-06 PPO trainer**
- MP-06.1 A PPO trainer (clipped objective, GAE, observation normalisation, bounded actions) trains
  from a TOML config and writes checkpoints and a log to a run folder with the config, seed and
  commit.
- MP-06.2 On a toy control task it reaches a return named in the phase spec within a time limit a CI
  smoke test can run.
- MP-06.3 A policy exports to ONNX; Rust inference with `tract` matches PyTorch within 1e-4 on 100
  stored inputs.
- MP-06.4 A run can be resumed from its checkpoint and continues the same learning curve.

**Rules for every task**

- Tests first. A Python test that proves an AC has `# AC: MP-06.n` directly above `def test_…`, in a
  file `tests/trainer/test_*.py`; Rust `// AC: MP-06.n` directly above `#[test]`.
- Python: `from __future__ import annotations`, type hints, a docstring on every public item,
  `logging` and no `print`, `pathlib`, files below 300 lines. No `noqa`, `skip` or `xfail` without a
  written reason. Text is written as UTF-8 with `newline=""`.
- Rust library code: no `unwrap`, `expect`, `panic`, `print`, `allow`; every public item documented;
  clippy pedantic is an error.
- Only `motion_trainer/ppo.py` imports `rsl_rl` or `tensordict`.
- Before each commit of Python: `uv run --locked ruff format`, `uv run --locked ruff check`,
  `uv run --locked pytest tests/trainer`. Of Rust: `cargo fmt --all`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo nextest run -p motion-policy --locked`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`.
- Commits: `feat(trainer): …`, at most 72 characters, body wrapped at 100, footers `Refs: MP-06.n`,
  `Phase: P06`, `Co-Authored-By: Claude Code <noreply@anthropic.com>`.

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. `run.json` keeps command, commit, versions and target iterations per start, so a resumed run
   shows what each part ran with. `--resume` without `--iterations` uses the newest start's target,
   because `config.toml` stays byte for byte as given.
2. Resuming a finished run without more iterations logs that there is nothing to do and exits 0. A
   target below the newest checkpoint is an error.
3. A new run outside a git checkout is refused: G3 wants the commit of every run.
4. The environment is created and checked before the run folder, so a wrong config leaves no folder.
5. A loss that is not finite stops the run like an observation that is not finite.
6. Renaming a checkpoint folder is tried again for up to 5 s on `PermissionError`: on Windows a
   virus scanner or an open Explorer window holds files for a moment.
7. `[env.args]` must be written even when empty: §5.4 allows a default only for `device`.
8. The empty batch is valid in `Policy::act` and gives no actions.

## Review Focus

- A step in which an environment terminates and is cut off at once: it counts as terminated, no
  value is added (Task 2).
- `NaN` in `final_obs` outside the mask: ignored; inside: an error that names the term (Task 2).
- A resume after a crash that left a `.tmp` folder and half a log line: both are gone, the run goes
  on (Tasks 5 and 6).
- A layout with `N·m` and a run folder with spaces, on Windows: the text comes back byte for byte
  (Task 5).
- An observation that never changes (spread 0) and a single environment: finite losses (Task 3).

---

### Task 1: The Python project and the config

**Files:**
- Create: `python/motion_trainer/pyproject.toml`, `python/motion_trainer/README.md` (one paragraph;
  Task 7 fills it), `python/motion_trainer/src/motion_trainer/{__init__,config}.py`,
  `tests/trainer/test_config.py`
- Modify: `pyproject.toml`, `uv.lock`

**Interfaces:**
- Produces, in `motion_trainer.config`:
  - frozen dataclasses `EnvConfig(factory: str, num_envs: int, args: dict[str, Any])`,
    `TrainConfig(iterations: int, steps_per_env: int, checkpoint_every: int, reward_scale: float)`,
    `PpoConfig(gamma, lam, clip: float, epochs, minibatches: int, learning_rate, desired_kl,
    entropy_coef, value_coef, max_grad_norm: float)`,
    `NetworkConfig(hidden: tuple[int, ...], activation: str)`,
    `Config(name: str, seed: int, torch_threads: int, env, train, ppo, network, device: str = "cpu")`
  - `class ConfigError(ValueError)`, `parse(text: str) -> Config`, `load(path: Path) -> Config`,
    `check_iterations(iterations: int, checkpoint_every: int) -> None` (raises `ConfigError`)

- [ ] **Step 1: The project.** Root `pyproject.toml`: `dependencies = ["motion-trainer"]`; `dev` gets
  `onnxruntime==1.32.0`; new groups `cpu` and `cuda`, both `["torch==2.16.0"]`; and

```toml
[tool.uv]
package = false
default-groups = ["dev", "cpu"]
conflicts = [[{ group = "cpu" }, { group = "cuda" }]]

[tool.uv.workspace]
members = ["python/motion_trainer"]

[tool.uv.sources]
motion-trainer = { workspace = true }
torch = [
    { index = "pytorch-cpu", group = "cpu" },
    { index = "pytorch-cu132", group = "cuda" },
]

[[tool.uv.index]]
name = "pytorch-cpu"
url = "https://download.pytorch.org/whl/cpu"
explicit = true

[[tool.uv.index]]
name = "pytorch-cu132"
url = "https://download.pytorch.org/whl/cu132"
explicit = true
```

  The tables `[tool.ruff*]` stay untouched (protected). The package: name `motion-trainer`, version
  0.1.0, `requires-python = ">=3.14,<3.15"`, build backend `uv_build>=0.13,<0.14`, script
  `motion-train = "motion_trainer.cli:main"` (added in Task 6), dependencies pinned with `==` to
  what `uv lock` resolves: `torch==2.16.0`, `rsl-rl-lib==6.1.0`, `gymnasium==1.4.0`,
  `tensorboard==2.22.0`, `numpy`, `tensordict`, `onnx`, `onnxscript`. Run `uv lock`, then
  `uv run --locked python -c "import motion_trainer, torch; print(torch.__version__)"`.
  Check in `uv.lock` that Linux and Windows get a `+cpu` build in group `cpu` and `+cu132` in `cuda`.

- [ ] **Step 2: Failing tests** in `test_config.py`, with one valid text `VALID` (the settings of the
  smoke test, §8) and a helper that replaces one line:
  - `test_a_valid_config_parses`: every value arrives; `device` left out gives `"cpu"`.
  - `test_every_missing_key_is_named`: parametrised over every key but `device`, and every table;
    `pytest.raises(ConfigError, match="ppo.gamma")` and so on (path `table.key`).
  - `test_an_unknown_key_is_named`: at top level, in each table; not inside `env.args`.
  - `test_a_wrong_type_is_named`: `true` for an int, `"8"` for an int, `1.5` for an int, a string for
    `hidden`; an int for a float is accepted and becomes a float.
  - `test_a_value_out_of_range_is_named`: name `../x`, `A` and empty; seed -1; `torch_threads` 0;
    device `gpu`; factory without `:`; `num_envs` 0; `iterations` 0; `steps_per_env` 0;
    `reward_scale` 0, `nan`, `inf`; `gamma` 1.1; `lam` -0.1; `clip` 0; `epochs` 0; `minibatches` 0
    and more than `num_envs * steps_per_env`; `learning_rate` 0; `desired_kl` 0; `entropy_coef` -1;
    `value_coef` -1; `max_grad_norm` 0; `hidden` empty and with a 0; activation `foo`.
  - `test_iterations_must_be_a_multiple_of_checkpoint_every`: 100 and 30 raises, naming both.
  - `test_broken_toml_is_a_config_error`.
- [ ] **Step 3: Run them**, expected: import error.
- [ ] **Step 4: Implement.** Types come from the dataclass fields (`typing.get_type_hints`), so a new
  key is one new field plus its range rule. Activations: `elu`, `selu`, `relu`, `lrelu`, `tanh`,
  `sigmoid`, `softplus`, `gelu`, `swish`, `mish`.
- [ ] **Step 5: Run** the checks, expected: pass, also `uv run --locked pytest`.
- [ ] **Step 6: Commit** `feat(trainer): python package with a checked config`.

### Task 2: Environments and the toy task

**Files:**
- Create: `python/motion_trainer/src/motion_trainer/envs.py`, `tests/trainer/conftest.py`,
  `tests/trainer/support/{trainer_toy.py,pendulum.layout.json}`, `tests/trainer/test_envs.py`

**Interfaces:**
- Consumes: `EnvConfig`.
- Produces, in `motion_trainer.envs`:
  - `class EnvironmentProblem(RuntimeError)`
  - `create(config: EnvConfig) -> gymnasium.vector.VectorEnv` (calls `factory(num_envs=…, **args)`)
  - frozen `EnvInfo(layout_json: str, physics_json: str | None, observation_size: int,
    action_size: int, observation_names: tuple[str, ...], reward_terms: tuple[str, ...])`;
    `observation_names` has one `term.component` per number
  - `inspect(env: VectorEnv, num_envs: int) -> EnvInfo` (all refusals of §5.3)
  - frozen `Step(observations, rewards, done, timed_out, final_observations: np.ndarray,
    reward_terms: np.ndarray | None)`: float32 `[N, obs]`, float64 `[N]`, bool `[N]`, bool `[N]`,
    float32 `[N, obs]` with zeros outside the mask, float32 `[N, terms]`
  - `reset(env, info: EnvInfo, seed: int, iteration: int) -> np.ndarray`
  - `step(env, info: EnvInfo, actions: np.ndarray, iteration: int) -> Step`
- Produces, for tests: `trainer_toy.make(num_envs: int) -> VectorEnv` (Pendulum as in §8, with
  `layout_json` set from the file); `conftest.py` puts `tests/trainer/support` on `sys.path`.

- [ ] **Step 1: The layout file** `pendulum.layout.json`, name `pendulum`, version 1: observations
  `direction` (size 2, unit `1`, components `cos`, `sin`) and `angular_velocity` (size 1, `rad/s`,
  `rate`); action `torque` (size 1, `N·m`, component `hinge`, low `[-2.0]`, high `[2.0]`). Every
  description starts with "Toy task of the trainer's tests:".
- [ ] **Step 2: Failing tests.** `FakeEnv(VectorEnv)` in the test file replays given step results.
  - `test_the_pendulum_is_accepted`: sizes 3 and 1, names `("direction.cos", "direction.sin",
    "angular_velocity.rate")`, `physics_json is None`.
  - `test_refusals_name_the_difference`, parametrised: observation space of two dimensions, a `Dict`
    space; action space `Box(-2, 2)`; autoreset `NEXT_STEP`, `DISABLED` and missing; another
    `num_envs` than asked; no `layout_json`; a layout that is not JSON; layout sizes that do not add
    up, for observations and for actions; a factory that does not exist or returns no `VectorEnv`.
  - `test_final_obs_in_both_forms`: a float array and an object array give equal `Step`s; an episode
    end with no `final_obs`, or with an ended row outside `_final_obs`, is an `EnvironmentProblem`.
  - `test_nan_outside_the_mask_is_ignored` and `test_nan_inside_the_mask_names_the_term`.
  - `test_what_is_not_finite_names_iteration_environment_and_term`: observation at reset and at a
    step, reward; the message has the iteration, the environment index and `direction.sin` or
    `reward`. A float64 `1e300` in an observation counts as not finite after conversion.
  - `test_terminated_and_cut_off_counts_as_terminated`: `done` true, `timed_out` false.
  - `test_physics_and_reward_terms_are_taken_over`: `physics_json` unchanged; `reward_terms` from
    the attribute and `infos["reward_terms"]`; `None` when the environment has none.
- [ ] **Step 3: Run, implement, run** `uv run --locked pytest tests/trainer/test_envs.py`.
- [ ] **Step 4: Commit** `feat(trainer): check environments and read their steps`.

### Task 3: The learner

**Files:**
- Create: `python/motion_trainer/src/motion_trainer/ppo.py`, `tests/trainer/test_ppo.py`

**Interfaces:**
- Consumes: `PpoConfig`, `NetworkConfig`, `Step`.
- Produces, in `motion_trainer.ppo`:
  - `class TimeoutPPO(rsl_rl.algorithms.PPO)`: `process_env_step` as §4.2 says
  - `resolve_device(name: str) -> torch.device`: `ConfigError` when it is not available
  - frozen `UpdateStats(value_loss, surrogate_loss, entropy_loss, learning_rate, policy_std: float)`
  - `class Learner(ppo: PpoConfig, network: NetworkConfig, *, num_envs: int, steps_per_env: int,
    observation_size: int, action_size: int, device: torch.device)` with `act(observations:
    np.ndarray) -> np.ndarray`, `record(step: Step, reward_scale: float) -> None`,
    `update(observations: np.ndarray) -> UpdateStats` (returns first, then the update),
    `state() -> dict[str, Any]`, `load(state: dict[str, Any]) -> None`,
    `policy() -> torch.nn.Module` (a CPU copy in eval mode: raw observations to mean actions)

- [ ] **Step 1: Failing tests.**
  - `test_advantages_match_values_worked_out_by_hand` (`# AC: MP-06.1`): 3 steps, 2 environments,
    `gamma` 0.5, `lam` 0.5, the critic replaced by one that returns the first observation. Environment
    0 terminates in step 1, environment 1 is cut off in step 1 with a `final_obs` whose value differs
    from the observation before it. `storage.returns` equals the numbers written out in the test
    with their derivation; `final_obs` of the terminated one has a large value that must not appear.
  - `test_the_clipped_loss_is_flat_outside_the_range` (`# AC: MP-06.1`): `epochs` 1, `minibatches` 1,
    `value_coef` 0, `entropy_coef` 0. With old log probabilities shifted so that the ratio is beyond
    the clip range in the direction the advantage rewards, for every sample, the actor's parameters
    do not change in `update`; without the shift they do.
  - `test_the_normaliser_matches_known_data` (`# AC: MP-06.1`): after two rollouts of known
    observations, mean and spread equal numpy's over all of them, relative 1e-4.
  - `test_actions_stay_inside_for_extreme_outputs` (`# AC: MP-06.1`): the last layer's bias set to
    ±1e4 and ±1e6 in every combination of the two Beta parameters: 1,000 samples and the mean are
    finite and in -1..1.
  - `test_reward_scale_reaches_the_learner_only`: `storage.rewards` is scaled, the `Step` unchanged.
  - `test_an_observation_that_never_changes_gives_finite_numbers`, `test_one_environment_learns`,
    `test_uneven_minibatches_use_every_sample` (3 environments, 5 steps, 4 minibatches).
  - `test_state_survives_a_round_trip`: `torch.save`, `torch.load(weights_only=True)`, `load` into a
    fresh learner; then the same seed and rollout give equal state, bit for bit, learning rate too.
  - `test_a_missing_device_is_an_error`: `torch.cuda.is_available` patched to false.
  - `test_only_ppo_imports_rsl_rl`: the sources of the other modules do not contain `rsl_rl` or
    `tensordict` as an import.
- [ ] **Step 2: Run, implement, run.** Actor: `MLPModel` with `obs_normalization=True` and
  `{"class_name": "BetaDistribution"}`; critic the same without distribution; schedule `adaptive`.
  Both under the observation group `policy`. Acting and recording run in `torch.inference_mode()`.
  Rewards become float32 before they go to the device (MPS has no float64).
- [ ] **Step 3: Commit** `feat(trainer): learner on rsl_rl with exact timeouts`.

### Task 4: Export

**Files:**
- Create: `python/motion_trainer/src/motion_trainer/export.py`, `tests/trainer/test_export.py`

**Interfaces:**
- Consumes: `Learner.policy()`.
- Produces: `export_onnx(policy: torch.nn.Module, observation_size: int, path: Path) -> None`.

- [ ] **Step 1: Failing tests**, run with ONNX Runtime.
  - `test_onnx_matches_torch` (`# AC: MP-06.3`): a learner whose normaliser saw data with a mean of 5
    and a spread of 3; 100 inputs, as one batch and one by one, largest difference at most 1e-4.
  - `test_the_file_has_the_promised_form`: input `obs`, output `actions`, both float32 with a
    symbolic first dimension; opset 18; `graph.value_info` empty; no external data file beside it.
  - `test_a_policy_with_one_action_and_one_observation_exports`.
- [ ] **Step 2: Implement** as §6.3 says and run.
- [ ] **Step 3: Commit** `feat(trainer): export the policy to onnx`.

### Task 5: Run folder and log

**Files:**
- Create: `python/motion_trainer/src/motion_trainer/{run_folder,log}.py`,
  `tests/trainer/{test_run_folder,test_log}.py`

**Interfaces:**
- Consumes: `Config`, `load`, `EnvInfo`, `UpdateStats`.
- Produces, in `run_folder`:
  - `class RunFolderError(RuntimeError)`
  - frozen `Start(time: str, first_iteration: int, iterations: int, command: str, commit: str,
    dirty: bool, versions: dict[str, str])`; versions of `python`, `torch`, `rsl_rl`, `gymnasium`
  - `describe_start(first_iteration: int, iterations: int, command: str, repo: Path) -> Start`: time
    in UTC, ISO 8601; commit and dirty from `git` in `repo`; versions through `importlib.metadata`
  - `class RunFolder` with `path: Path`; `RunFolder.create(runs: Path, config_text: bytes,
    config: Config) -> RunFolder`; `RunFolder.open(path: Path) -> RunFolder` (removes leftover `.tmp`
    folders); `config() -> Config`; `starts() -> list[Start]`; `add_start(start: Start) -> None`;
    `newest_checkpoint() -> Checkpoint | None`; `save_checkpoint(iteration: int, state: dict,
    info: EnvInfo, write_policy: Callable[[Path], None]) -> Checkpoint`
  - frozen `Checkpoint(path: Path, iteration: int)` with `state() -> dict` (`weights_only=True`, to
    the CPU), `check_environment(info: EnvInfo) -> None` (`RunFolderError` when layout or physics
    text differs, or one of them is there and the other not)
- Produces, in `log`:
  - frozen `Iteration(iteration: int, env_steps: int, mean_return: float | None,
    mean_length: float | None, stats: UpdateStats, collect_seconds: float, learn_seconds: float,
    reward_terms: dict[str, float] | None)`
  - `class RunLog(folder: Path, first_iteration: int)`: a context manager; drops the lines after
    `first_iteration`, passes `purge_step=first_iteration + 1` to TensorBoard; `write(entry:
    Iteration) -> None` flushes both

- [ ] **Step 1: Failing tests.**
  - `test_a_new_run_keeps_the_config_byte_for_byte` (CRLF and a comment included), and refuses a
    folder that exists.
  - `test_run_json_has_seed_device_and_one_entry_per_start` (`# AC: MP-06.1`): the commit equals
    `git rev-parse HEAD` of a repository made in `tmp_path`; `dirty` follows a changed tracked file
    and not an untracked one; no repository is a `RunFolderError`.
  - `test_a_checkpoint_has_every_file` (`# AC: MP-06.1`): `state.pt`, `policy.onnx`, `layout.json`,
    `physics.json`; without physics that file is missing. The bytes of `layout.json` equal the UTF-8
    of the text, with `N·m` and with `\n` and `\r\n` inside, in a folder with a space and an umlaut.
  - `test_a_checkpoint_is_whole_or_absent`: `write_policy` that raises leaves no `000020`; `open`
    removes `000020.tmp`; `newest_checkpoint` ignores it and sorts by number (`999999` before
    `1000000`).
  - `test_renaming_is_tried_again`: `os.replace` patched to fail twice with `PermissionError`; after
    5 s (clock patched) the error comes through.
  - `test_another_environment_is_refused`: other layout, other physics, physics missing on either
    side; the message says which file.
  - `test_the_log_has_one_line_per_iteration`: keys `iteration`, `env_steps`, `mean_return`,
    `mean_length`, `value_loss`, `surrogate_loss`, `entropy_loss`, `learning_rate`, `policy_std`,
    `collect_seconds`, `learn_seconds`, and `reward_terms` only when given; `null` when no episode
    ended; a value that is not finite is refused.
  - `test_opening_the_log_drops_later_lines`: lines 1 to 5 and half a line, opened at 3, leave 1 to 3
    unchanged; a broken line before that is a `RunFolderError` with its number.
  - `test_tensorboard_has_the_same_numbers`: read back with TensorBoard's `EventAccumulator`.
- [ ] **Step 2: Run, implement, run.** `state.pt` holds `{"iteration": n, "learner": state}`.
  `run.json` holds `name`, `seed`, `device`, `starts`, and is replaced through a temporary file.
- [ ] **Step 3: Commit** `feat(trainer): run folder, checkpoints and log`.

### Task 6: The loop, the command and resume

**Files:**
- Create: `python/motion_trainer/src/motion_trainer/{loop,cli}.py`,
  `tests/trainer/{test_loop,test_resume,test_cli}.py`, `tests/trainer/support/pendulum.toml`
- Modify: `python/motion_trainer/pyproject.toml` (the script), `uv.lock`

**Interfaces:**
- Consumes: everything above.
- Produces:
  - `loop.segment_seed(seed: int, iteration: int) -> int`:
    `int(np.random.SeedSequence([seed, iteration]).generate_state(1)[0])`; `iteration` is the number
    of finished iterations at the start of the segment
  - `loop.start(config_path: Path, runs: Path, command: str, repo: Path) -> RunFolder`
  - `loop.resume(run: Path, iterations: int | None, command: str, repo: Path) -> RunFolder`
  - `cli.main(argv: Sequence[str] | None = None) -> int`: 0; 2 with one logged line for
    `ConfigError`, `RunFolderError`, `EnvironmentProblem`; runs go to `runs/` of the working folder

- [ ] **Step 1: `pendulum.toml`**: name `pendulum`, seed 0, device `cpu`, factory
  `trainer_toy:make`, and the settings of §8, with `clip` 0.2, `value_coef` 1.0,
  `max_grad_norm` 1.0, activation `elu`.
- [ ] **Step 2: Failing tests.** `small(config, **changes)` in `support/trainer_configs.py` writes a
  variant: 2 environments, 8 steps, 4 iterations, checkpoint every 2, 2 epochs, 2 minibatches.
  - `test_a_run_leaves_the_folder_of_the_spec` (`# AC: MP-06.1`): exactly the files of §6.1 without
    `physics.json`, checkpoints `000002` and `000004`, 4 log lines, `config.toml` as given, seed and
    commit in `run.json`.
  - `test_every_segment_starts_with_its_own_seed`: a recording environment sees `reset` with
    `segment_seed(seed, 0)` and `segment_seed(seed, 2)`, and nothing else.
  - `test_returns_and_lengths`: a fake environment with known rewards: episodes that end in the last
    step of a rollout, several in one step, none in an iteration (`null`), one that spans two
    iterations of a segment; episodes cut by a segment's end are not counted; `reward_scale` does not
    show.
  - `test_reward_terms_are_averaged`.
  - `test_a_wrong_config_leaves_no_folder`, `test_a_loss_that_is_not_finite_stops_the_run`,
    `test_the_environment_is_closed_after_an_error`.
  - `test_a_resumed_run_equals_the_uninterrupted_one` (`# AC: MP-06.4`): 4 iterations in one go; 2,
    then `python -m motion_trainer.cli --resume … --iterations 4` in a process of its own
    (`PYTHONPATH` with the support folder). Networks, normaliser, optimiser, iteration and every log
    value but the seconds are equal, bit for bit.
  - `test_resume_after_a_crash` (`# AC: MP-06.4`): a run stopped by an exception in iteration 4, with
    a `.tmp` folder and half a log line added, ends equal to the uninterrupted one.
  - `test_resume_without_a_checkpoint_starts_from_the_beginning`,
    `test_a_finished_run_has_nothing_to_do` (no new start, log unchanged),
    `test_resume_keeps_the_target_of_the_last_start`,
    `test_refused_resumes`: `--iterations` 5 with `checkpoint_every` 2, below the checkpoint, another
    layout, other physics, a folder that is no run.
  - `test_another_version_or_commit_is_a_warning` (`caplog`).
  - `test_cli`: a new run by `main([...])`; a wrong config gives 2 and one line without a traceback;
    `--iterations` without `--resume` is a usage error.
- [ ] **Step 3: Run, implement, run.** Order of a segment: seed PyTorch, reset, `checkpoint_every`
  times collect and update, log line, then the checkpoint. PyTorch is also seeded with the run seed
  before the networks are made. `cli.py` ends with `if __name__ == "__main__"`.
- [ ] **Step 4: Commit** `feat(trainer): training loop, command and exact resume`.

### Task 7: Smoke test, stored policy, README

**Files:**
- Create: `tests/trainer/{test_smoke,test_stored_policy,test_gpu}.py`, `tests/trainer/make_fixture.py`,
  `tests/trainer/support/trainer_play.py`, `crates/motion-policy/tests/fixtures/pendulum/**` (made by
  the script)
- Modify: `.gitattributes` (`*.onnx -text`, `*.pt -text`), `python/motion_trainer/README.md`

**Interfaces:**
- Produces: `trainer_play.mean_return(policy: Path, episodes: int, seed: int) -> float` (ONNX Runtime
  in Pendulum, one episode per environment); the fixture folder `pendulum/checkpoint/` (as §6.1) and
  `pendulum/reference.json`: `{"observations": [[…] × 100], "actions": [[…] × 100]}`.

- [ ] **Step 1: `test_the_toy_task_is_learned_in_time`** (`# AC: MP-06.2`): trains `pendulum.toml`
  through `cli.main`, measures only that call, then plays the last checkpoint's `policy.onnx`:
  mean return at least -400 over 100 episodes, at most 120 s. Limits as constants with the spec's
  section. Run it; note return and seconds in the report. Do not change a limit or a setting.
- [ ] **Step 2: `make_fixture.py`**: trains `pendulum.toml` in a temporary folder, copies the last
  checkpoint, draws 100 observations with `numpy.random.default_rng(6)` from the layout's real range
  (an angle's cosine and sine, a rate in -8..8), writes PyTorch's outputs of the exported module.
  It takes no arguments and says in its docstring how to run it. Run it once.
- [ ] **Step 3: `test_the_stored_state_exports_to_the_stored_reference`** (`# AC: MP-06.3`): a
  `Learner` loads the stored `state.pt`, exports again, ONNX Runtime gives the reference within 1e-4;
  the stored `policy.onnx` does too; and `test_the_normaliser_matters`: without the normaliser's mean
  and spread the outputs differ by more than 0.01 somewhere.
- [ ] **Step 4: `test_gpu.py`**: `needs("mps")` and `needs("cuda")`: the small config on that device,
  an export, and the checkpoint loaded on the CPU gives the same actions within 1e-4. Run
  `uv run --locked pytest tests/trainer/test_gpu.py --needs mps` on this Mac.
- [ ] **Step 5: README**: what the package does, the three commands of §5.5, the CUDA command
  (`uv run --no-group cpu --group cuda motion-train …`), the config with one line per key, what an
  environment must offer, the run folder, what resume promises per device, the advice of §6.4 that a
  segment covers several episode lengths, and that segments restart all episodes.
- [ ] **Step 6: Commit** `feat(trainer): smoke test, stored policy and readme`.

### Task 8: The crate `motion-policy`

**Files:**
- Create: `crates/motion-policy/{Cargo.toml,README.md}`, `src/{lib,error,policy}.rs`,
  `tests/{policy,refusals}.rs`
- Modify: `Cargo.toml` (`motion-policy = { path = "crates/motion-policy" }`,
  `tract-onnx = "=0.23.12"`), `Cargo.lock`

**Interfaces:**
- Consumes: `motion_formats::layout::{Layout, load}`, `motion_formats::physics::PhysicsSettings`, the
  fixture of Task 7.
- Produces:

```rust
pub enum World<'a> { Rapier(&'a PhysicsSettings), NoRapier }
pub struct Policy { /* private */ }
impl Policy {
    pub fn load(folder: &Path, expected_layout: &Layout, world: World<'_>) -> Result<Self, PolicyError>;
    pub fn layout(&self) -> &Layout;
    pub fn act(&self, observations: &[f32]) -> Result<Vec<f32>, PolicyError>;
}
#[non_exhaustive]
pub enum PolicyError {
    Read { path: PathBuf, source: std::io::Error },
    Format { path: PathBuf, source: FormatError },
    Network { path: PathBuf, message: String },
    LayoutDiffers { found: String, expected: String },      // "<name> v<layout_version>"
    PhysicsDiffers { keys: Vec<&'static str> },
    PhysicsMissing { path: PathBuf },
    PhysicsUnexpected { path: PathBuf },
    NetworkSize { what: &'static str, found: usize, expected: usize },
    Length { found: usize, size: usize },
    NotFinite { what: &'static str, row: usize, column: usize },
    Inference { message: String },
}
```

- [ ] **Step 1: Failing tests.** Helpers copy the fixture into a `tempfile::tempdir()`.
  - `tract_matches_pytorch_on_the_stored_inputs` (`// AC: MP-06.3`): 100 inputs as one batch and one
    by one, limit 1e-4; also 7 rows, to prove the batch is free.
  - Refusals, one test each, asserting the variant: each of the three files missing; a layout that is
    broken; a layout that differs in one `high`; `physics.json` that differs in `solver_iterations`
    names exactly that key; physics missing where a world is given and present where none is; a
    `policy.onnx` that is no ONNX; a layout with one more observation and one with one more action,
    both on file and as expected layout, give `NetworkSize`; 4 numbers for 3 observations; NaN and
    infinity in row 1 name row and column. Equal physics load. An empty slice gives no actions.
- [ ] **Step 2: Run, implement, run.** Load with the batch left symbolic, `into_optimized`,
  `into_runnable`; read the sizes from the input and output facts. `tract`'s error becomes text,
  because its type is not ours to expose.
- [ ] **Step 3: README** of the crate, a few lines: what it loads and refuses, that `act` gives -1..1
  and `scale_action` of P05's `motion-env` maps to units.
- [ ] **Step 4:** `cargo deny --locked check` passes; `cargo xtask gate --only lints,deny,docs`.
- [ ] **Step 5: Commit** `feat(trainer): play policies in rust with tract`.

### After the tasks

Final review loop (`CLAUDE.md`), `cargo xtask gate`, `cargo xtask ac-trace --phase P06`, the pull
request. `docs/status.md`, "Needs Jann": the gate on Windows, and a short CUDA run
(`uv run --no-group cpu --group cuda pytest tests/trainer/test_gpu.py --needs cuda`).
