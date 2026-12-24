# P06 · PPO trainer — phase spec

Status: accepted when Jann merges this file · 24 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P06
Decision: `docs/decisions/0011-rsl-rl-behind-our-own-training-loop.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming, or a proposal he confirmed there.
**(P05)** is agreed with the session of P05, subject to Jann. **(call)** is a choice of this spec
that he has not discussed; correct it in the review.

## 1. Goal

A trainer that takes any batch of environments, trains a policy with PPO from a TOML config, and
leaves behind checkpoints that can be resumed, copied and played in Rust. P09, P10 and P12 plug
their tasks into it without changing it.

**Not in this phase:** environments with physics (P05, P09), rewards and randomisation of real tasks
(P09, P10), the commands `motion train` and `motion eval` (P09), recurrent networks, separate inputs
for the critic, other algorithms, training on several GPUs.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-06 PPO trainer**
- MP-06.1 A PPO trainer (clipped objective, GAE, observation normalisation, bounded actions) trains
  from a TOML config and writes checkpoints and a log to a run folder with the config, seed and
  commit.
- MP-06.2 On a toy control task it reaches a return named in the phase spec within a time limit a CI
  smoke test can run.
- MP-06.3 A policy exports to ONNX; Rust inference with `tract` matches PyTorch within 1e-4 on 100
  stored inputs.
- MP-06.4 A run can be resumed from its checkpoint and continues the same learning curve.

## 3. State of the art

Checked on 24 Dec 2026. Versions, licences and dates are from GitHub and PyPI. "Probed" means run on
macOS (M1 Pro), Python 3.14.4, PyTorch 2.16.0, in a throwaway project.

| Part | Candidates | Finding | Choice |
|---|---|---|---|
| PPO | [rsl_rl](https://github.com/leggedrobotics/rsl_rl) 6.1.0 (BSD-3, 7 Dec 2026) | Made for legged robots, by ETH Zurich and NVIDIA. Has clipping, GAE, an observation normaliser, a Beta distribution for bounded actions, and an ONNX wrapper that includes the normaliser. Probed: learns, resumes, exports. Gaps in §4.2 | **used as a library** |
| | [Stable-Baselines3](https://github.com/DLR-RM/stable-baselines3) 2.9.2 (MIT, Oct 2026) | Mature and maintained. Not probed beyond installing it. Its code has no Beta distribution; not aimed at this kind of task | no |
| | [skrl](https://github.com/Toni-SM/skrl) 2.1.2 (MIT, Nov 2026), [TorchRL](https://github.com/pytorch/rl) 0.15.0 (MIT, Nov 2026) | Maintained. Broader frameworks than we need; not probed | no |
| | [CleanRL](https://github.com/vwxyzjn/cleanrl) (last push Apr 2026) | Single files to copy, no library: we would own the code | no |
| | [PufferLib](https://github.com/PufferAI/PufferLib) 3.0.0 on PyPI (MIT) | Requires `numpy<2.0`, which rules it out next to our other packages | no |
| Algorithm | [FlashSAC](https://arxiv.org/abs/2604.04539) (Apr 2026) | Its authors report better results and shorter training than PPO in GPU simulators. The umbrella asks for PPO. rsl_rl has a SAC with parts of FlashSAC since 6.0, so the way there stays open | PPO |
| Export | `torch.onnx.export` | One network, one call. Probed with `tract`, see §6.3 | **used** |
| | [LEAPP](https://github.com/nvidia-isaac/leapp) 0.9.0 (Apache-2.0, alpha, Dec 2026) | Probed: exports our network. Made for pipelines spread over many functions; its README advises to call the exporter directly when everything fits one module and the player is one's own. That is our case | no |
| Inference in Rust | [`tract-onnx`](https://github.com/sonos/tract) 0.23.12 (MIT or Apache-2.0, 18 Dec 2026) | Named by MP-06.3. Probed: largest difference to PyTorch 3.6e-7 on 100 inputs. Its dependencies pass the licences in `deny.toml` | **used** |
| Environment interface | [Gymnasium](https://github.com/Farama-Foundation/Gymnasium) 1.4.0 (MIT, Oct 2026) | `VectorEnv`, named by MP-05.2 | **used** |
| Toy task | Gymnasium's `Pendulum-v1` | Exists, needs no physics engine, about 14 to 35 s of training on one thread | **used** |
| Log | TensorBoard 2.22.0 (Apache-2.0) | rsl_rl depends on it anyway | **used**, next to JSON lines |

**Are we rebuilding something that exists?** Only the training loop. rsl_rl has one
(`OnPolicyRunner`), but it keeps the current observations in a local variable, so nothing can reset
the environments at a checkpoint, and its checkpoints hold no random state. §4.1 has the options.

**Is the plan still the state of the art?** PPO is no longer the fastest reported method, but it is
what the umbrella asks for.

## 4. Architecture

### 4.1 Options

| | What we write | Trade-off |
|---|---|---|
| A. All of rsl_rl, with its runner | An adapter for the environment | Least code. No exact resume; config, log and checkpoints in its formats |
| **B. rsl_rl's PPO, networks and storage, our loop (Jann)** | Loop, config, log, checkpoints, the timeout fix | A few hundred lines. The learning maths stays in code that others use and test |
| C. Our own PPO | Everything | Full control, but every subtle bug is ours, and R2 could fail because of the trainer and not because of Rapier |

### 4.2 What we have to add to rsl_rl

- **Timeouts.** For an episode that was cut off by time, rsl_rl adds `gamma · V(s)` with the
  observation *before* the last action. Right is the observation after it. A fix is
  [proposed upstream](https://github.com/leggedrobotics/rsl_rl/pull/284) and not merged. We subclass
  `PPO` and override `process_env_step`: it takes `final_obs` and `time_outs` out of `extras`, adds
  `gamma · V(final_obs)` to the reward of those rows, and calls the original without `time_outs`.
- **Random state.** Its checkpoint has networks, normaliser, optimiser and learning rate, but no
  random state. §6.4 needs none.
- **Pin.** 6.0 and 6.1 both had breaking changes, so the pin is `==6.1.0`. All imports of `rsl_rl`
  sit in one module (§5.1), so an upgrade touches one file.

### 4.3 The parts and how they talk

```text
config.toml ──> motion_trainer (Python) ──calls──> a Gymnasium VectorEnv
                       │                            (the bridge of P05, or the toy task)
                       v
          runs/<name>/checkpoints/000200/    files
                       │
                       v
                motion-policy (Rust, tract) ──> P09 to P12, later the engine
```

- **Python and Rust meet in files only.** The trainer never imports the bridge **(P05)**; the config
  names a function that creates the environments.
- **The trainer has no state outside the run folder.**
- **Loading a policy in Rust is a crate of its own**, `crates/motion-policy` **(Jann)**, and not
  code in a test, because P09 to P12 and later the engine need the same loader.

## 5. Design: the Python package

### 5.1 Layout of the project

Agreed with P05 **(P05)**: a uv workspace with one `uv.lock` at the root. The root project stays
`package = false` and keeps the settings of ruff and pytest.

| Path | Owner | Content |
|---|---|---|
| `crates/motion-bridge/`, `tests/bridge/` | P05 | the extension crate with its Python module |
| `python/motion_trainer/` | P06 | this package, built with `uv_build`, source in `src/motion_trainer/` |
| `tests/trainer/` | P06 | its tests; the gate counts tags only under `tests/` |
| root `pyproject.toml`, `uv.lock` | both | each phase adds only its own entries |

Whoever builds first adds `[tool.uv.workspace]`. The other merges `pyproject.toml` by hand and runs
`uv lock` again; `uv.lock` is never merged by hand.

Modules of `motion_trainer`, each with one job **(call)**: `config` (types and TOML), `envs` (create
and check the environments, turn a step into tensors), `ppo` (everything that touches rsl_rl),
`loop` (rollout, update, segments), `run_folder` (files, checkpoints, resume), `log`, `export`
(ONNX), `cli`.

### 5.2 PyTorch for each device

`device` is `"cpu"`, `"cuda"` or `"mps"` **(Jann)**. The networks and the update run there; the
environments always run on the CPU. A device that is not available is an error, never a silent
change to the CPU.

The root project has two dependency groups that exclude each other, `cpu` (in `default-groups`) and
`cuda`, both with `torch==2.16.0`, from the indexes `https://download.pytorch.org/whl/cpu` and
`…/whl/cu132`. `motion-trainer` itself depends on `torch==2.16.0` without an index. Probed with uv
0.13.17:

- `uv run --locked …`, which is what the gate calls, gets the CPU build on Linux and Windows, and
  the normal build on macOS, which includes MPS.
- `uv run --no-group cpu --group cuda …` gets the CUDA build. This is Jann's command on Windows
  (GeForce GTX 5080).

An extra with `sys_platform` markers instead of groups was probed too and is wrong: it locked the
CUDA build for every Windows and macOS install.

Learning speed, measured on the M1 Pro with made-up data (300 inputs, 28 outputs, 24 steps per
rollout, 5 epochs, 4 minibatches, Beta), in environment steps per second without any physics:

| Network, environments | CPU, 8 threads | MPS |
|---|---|---|
| 2×256, 512 | 15,198 | 54,263 |
| 3×512, 512 | 9,536 | 33,555 |
| 3×512, 2048 | 14,263 | 46,897 |

So on the CPU, learning can be slower than the physics. CUDA has not been measured.

### 5.3 The environment

The trainer takes a `gymnasium.vector.VectorEnv` and checks it once at the start. It refuses, with a
message that names the difference:

- an observation space that is not a `Box` of one dimension per environment, or an action space that
  is not `Box(-1, 1)`: the mapping to units is Rust's, on the environment's side **(P05)**;
- an autoreset mode other than `SAME_STEP` **(P05)**;
- a missing `layout_json`, or a layout whose sizes do not add up to the two spaces.

Two attributes of the environment, both text **(P05)**:

- `layout_json`: required **(call)**, because every checkpoint holds a policy that can be played.
  Python parses it to check the sizes and stores the text unchanged.
- `physics_json`: may be missing or `None` when there is no Rapier world, as in the toy task. It is
  never parsed. Without it no physics file is written, and none is invented.

`infos["final_obs"]` with the mask `infos["_final_obs"]` is accepted in two forms: a float array
`[N, obs]`, as the bridge gives it, and an object array with one entry per environment, as
Gymnasium's own `SyncVectorEnv` gives it. Rows outside the mask are not read.

An observation, final observation or reward that is not finite stops the run with an error that
names the iteration, the environment and the term of the layout.

### 5.4 Config

A TOML file, read with `tomllib` into frozen dataclasses. An unknown key, a missing key or a value
of the wrong type or range is an error that names the key. Nothing has a hidden default: a key
without a value in the file is an error, except `device` (`"cpu"`) **(call)**.

| Table | Keys |
|---|---|
| top level | `name`, `seed`, `device`, `torch_threads` |
| `[env]` | `factory` as `"module:function"`, `num_envs`, and `[env.args]`, passed on to the function |
| `[train]` | `iterations`, `steps_per_env`, `checkpoint_every`, `reward_scale` |
| `[ppo]` | `gamma`, `lam`, `clip`, `epochs`, `minibatches`, `learning_rate`, `desired_kl`, `entropy_coef`, `value_coef`, `max_grad_norm` |
| `[network]` | `hidden`, `activation`; the same for policy and critic, each with its own weights |

- `factory` is called as `function(num_envs=…, **args)` and returns the vector environment.
- `iterations` is a multiple of `checkpoint_every`, or the config is refused (§6.4).
- `name` follows the rule of a layout name (`a-z`, `0-9`, `-`, `_`), because it becomes a folder.
- `reward_scale` multiplies rewards for learning only; the log shows returns without it.
- The learning rate adapts to `desired_kl`, as in rsl_rl.

**Observation normalisation** and the **Beta distribution** are always on. The policy's output in
play is the mean of the distribution, between -1 and 1.

### 5.5 Commands

```text
uv run motion-train <config.toml>            # new run in runs/<name>/
uv run motion-train --resume runs/<name>     # go on from its newest checkpoint
uv run motion-train --resume runs/<name> --iterations 4000    # and train for longer
```

A new run refuses a folder that already exists. `runs/` is ignored by git already. The commands
`motion train …` of P09 call this one.

## 6. Design: files, export, resume

### 6.1 Run folder

```text
runs/<name>/
  config.toml          as given, byte for byte
  run.json             see below
  log.jsonl            one line per iteration
  tensorboard/         the same numbers
  checkpoints/000200/
    state.pt           networks, normaliser, optimiser, iteration
    policy.onnx
    layout.json        unchanged from the environment
    physics.json       unchanged; missing when there is no Rapier world
```

- **`run.json`** has the seed, the git commit and whether tracked files had changes, the command,
  the device, the versions of Python, PyTorch, rsl_rl and Gymnasium, and one entry per start with
  its time and first iteration, so a resumed run shows it. It is a log of ours and no contract.
- **A checkpoint folder is complete** **(Jann)**: any of them can be copied and played.
- **A checkpoint is whole or absent** **(call)**: it is written into `000200.tmp` and renamed. A
  leftover `.tmp` folder is ignored and removed by the next start.
- **Text is UTF-8 without a change of line ends** (`newline=""`): the layout contains `N·m`, and
  Windows would otherwise use another encoding and CRLF.
- **`log.jsonl`** per iteration: iteration, environment steps, mean return and length of the
  episodes that ended in it (`null` if none did), losses, learning rate, spread of the policy, and
  the seconds for collecting and learning. If the environment has `reward_terms` and
  `infos["reward_terms"]`, as the bridge does, also the mean of each term **(call)**. No average
  over earlier iterations, so there is nothing to restore on resume.

### 6.2 The policy

Input `obs`: `[batch, observations]`, float32, raw, in the order of the layout. Output `actions`:
`[batch, actions]`, float32, in -1 to 1. The normaliser is inside the network. The export runs on a
copy on the CPU, whatever the device.

### 6.3 Export and `tract`

`torch.onnx.export` with `dynamo=True`, opset 18, the batch as a dynamic dimension, weights inside
the file. The probe found one trap: the exporter notes inner shapes with the symbol `batch`, and
`tract` refuses the file when the input is pinned to a number ("Impossible to unify Sym(batch) with
Val(1)"). So the export deletes `graph.value_info` before saving. Probed with that: batches of 1 and
of 100 both load, largest difference 3.6e-7.

### 6.4 Resume

A run consists of segments of `checkpoint_every` iterations. **Every segment starts the same way, in
a run that was never interrupted too (Jann):** one number is derived from the run seed and the
segment's first iteration (`numpy.random.SeedSequence([seed, iteration])`), PyTorch is seeded with
it, and all environments are reset with it. So the checkpoint needs neither random state nor the
state of the environments, and P05 need not serialise a Rapier world. The cost is the episodes cut
off at each checkpoint.

- **On the CPU** a resumed run equals the uninterrupted one bit for bit, on the same machine with
  the same `torch_threads`. Probed: same returns, same weights.
- **On CUDA and MPS** the run goes on from the same state with the same seeds, but equal bits are
  not promised.
- **Log:** lines after the checkpoint are removed on resume, and TensorBoard is told the same
  (`purge_step`).
- **Refused:** a run whose environment now has another layout or other physics settings (the texts
  are compared), and `--iterations` that is not a multiple of `checkpoint_every`. Resume reads the
  config from the run folder and takes no other. Another commit, or other versions of PyTorch or
  rsl_rl than in `run.json`, are a warning.
- `state.pt` is loaded with `weights_only=True`.

Segments change the data slightly: after a reset all episodes start together. With episodes of
1,800 steps (30 s) and few steps between checkpoints this would favour the start of an episode, so
the README of the package advises that a segment covers several episode lengths.

## 7. Design: the crate `motion-policy`

A library with typed errors (`thiserror`), depending on `motion-formats` and `tract-onnx` (pinned
`=0.23.12`), and not on Rapier or Python.

- `Policy::load(folder, expected_layout, world)` reads a checkpoint folder. `world` is either the
  current `PhysicsSettings` or "no Rapier world".
- It refuses: a missing or unreadable file; a layout that differs from the expected one; physics
  settings that differ, naming every key from `PhysicsSettings::differences`; a `physics.json`
  missing where a world is given, or present where none is; a network whose input or output size
  does not match the layout.
- `Policy::act(observations)` takes the numbers of one or more characters, row after row, and gives
  the actions in -1 to 1. A length that is no multiple of the layout's size is an error, and so is a
  number that is not finite, in or out.
- Mapping -1..1 to units is not its job: `scale_action` in P05's crate `motion-env`, which knows no
  Python, does it for the bridge and for whoever plays a policy **(P05)**.

## 8. Tests

| AC | Proof |
|---|---|
| MP-06.1 | A short run from a TOML config leaves the run folder of §6.1 with config, seed and commit. The advantages match hand-calculated values for a rollout with one terminated and one timed-out episode, the timeout using `final_obs`. The clipped loss is flat outside the clip range. The normaliser matches the mean and spread of known data. Sampled and mean actions stay in -1..1 for extreme network outputs. |
| MP-06.2 | The smoke test below |
| MP-06.3 | A Rust test loads the stored policy and compares 100 stored inputs with PyTorch's outputs, limit 1e-4, as one batch and one by one |
| MP-06.4 | Four iterations in one go, and two, a new process state and two more: equal weights, optimiser and log values, bit for bit, on the CPU. Lines after the checkpoint are removed from the log first |

**Smoke test (MP-06.2) (Jann).** Gymnasium's `Pendulum-v1`, actions rescaled to -1..1, in
`SyncVectorEnv`. **The trained policy reaches a mean return of at least -400 over 100 episodes with
their own seeds, and training takes at most 120 s.** Settings: 16 environments, 128 steps, 100
iterations, checkpoint every 20, `gamma` 0.9, `lam` 0.95, 10 epochs, 8 minibatches, learning rate
1e-3, `desired_kl` 0.01, no entropy bonus, networks 2×64, `reward_scale` 0.1, one thread.

In the probe with these settings, segments included, eight seeds reached -178 to -220 in 18 to 35 s;
an untrained policy got -1,220. The wide margin is there because other systems compute slightly
different numbers and CI machines are slower.

**The toy task is test code:** its factory and its layout file live in `tests/trainer/`.

**Stored policy.** `crates/motion-policy/tests/fixtures/pendulum/` holds one checkpoint folder of
the toy task, trained so that the normaliser matters, and `reference.json` with the 100 inputs and
PyTorch's outputs. A committed script writes it. A Python test exports the stored `state.pt` again
and compares the result, run with ONNX Runtime (a development dependency), with the same reference,
so a change of the exporter cannot go unnoticed. `.onnx` and `.pt` files get `-text` in
`.gitattributes`, as `.msgpack` has.

**GPU tests** carry `@pytest.mark.needs("mps")` or `needs("cuda")`: a few iterations and an export.
They run on request and prove no AC.

## 9. Interfaces for other phases, contracts

| Phase | Gets |
|---|---|
| P05 | the expectations of §5.3; its spec (§5.4) states the same |
| P09, P10, P12 | the config with `factory` and `[env.args]`, the command of §5.5, the checkpoint folder of §6.1, `motion-policy` |
| P04, P08, P11 | `motion-policy`, where they play a policy |

**Contracts used:** the layout and the JSON text of the physics settings. **Contract changes
needed:** none.

**Protected paths in the build:** none expected.

## 10. Risks

| Risk | Handling |
|---|---|
| rsl_rl changes again or has a bug | Exact pin, one module that imports it, own tests of the advantages and the loss |
| Learning is slower than the physics | CUDA and MPS; the log separates collecting from learning, so P09 sees which half is slow |
| CUDA is not tested by a session | A short run on Jann's PC goes on "Needs Jann" with its command |
| The 120 s are too short on a slow CI machine | Three to six times what the probe took. If it fails, the limit is Jann's to change, not the build session's |
| P05 merges first and changes the root project | §5.1; P06 merges `main` and locks again |
| A pull request that changes only a fixture or a config runs no pytest | P05's gate PR (its spec §6) lets `python` run for every change of code |

## 11. Review Focus

The inputs most likely to break this phase:

- An environment that terminates and is cut off in the same step (it counts as terminated); several
  environments that end in one step; none that ends in a whole iteration; an episode that ends in
  the last step of a rollout.
- `final_obs` in both forms; `NaN` in the rows outside the mask (ignored) and inside it (an error).
- An observation that never changes (spread 0); a single environment; a rollout that does not divide
  evenly into minibatches.
- Resume after a crash between two checkpoints, with a leftover `.tmp` folder, with no checkpoint at
  all, of a finished run, and with more iterations.
- A layout with `N·m` on Windows; CRLF; a path with spaces; a run folder that is open in another
  program.
- A checkpoint made on CUDA or MPS and loaded on a CPU.
- `tract` with batches of 1 and more; a policy with one action; a `physics.json` that differs in one
  key.

## 12. Left to the plan

The order of tasks, the exact names in Python and Rust, how tests are split into files, and the
README of the package.
