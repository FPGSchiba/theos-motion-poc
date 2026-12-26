# motion-trainer

The PPO trainer of theos-motion-poc (phase P06). It reads a TOML config, trains a policy on a
Gymnasium vector environment with [rsl_rl](https://github.com/leggedrobotics/rsl_rl), writes
checkpoints and a log to a run folder, and exports every checkpoint's policy to ONNX, so that the
Rust crate `motion-policy` can play it. PPO uses the clipped objective, GAE, a normaliser of the
observations (inside the exported network) and a Beta distribution, so actions stay in -1..1.

## Commands

Run them from the repository root.

```text
uv run motion-train <config.toml>            # new run in runs/<name>/
uv run motion-train --resume runs/<name>     # go on from its newest checkpoint
uv run motion-train --resume runs/<name> --iterations 4000    # and train for longer
```

A new run refuses a folder that already exists, and a working folder that is not a git checkout,
because every run notes its commit.

`--iterations` is the total of the run, not a number to add. Without it, a resumed run goes on to
the total of its newest start. A run that already has its iterations is left as it is: the command
says that there is nothing to do and returns 0. A total below the newest checkpoint is an error.

On a machine with an NVIDIA GPU, use the CUDA build of PyTorch instead of the default one:

```text
uv run --no-group cpu --group cuda motion-train <config.toml>
```

`uv run --locked …` gets the CPU build on Linux and Windows, and the normal build on macOS, which
includes MPS.

To resume a CUDA run, give the same flags, or the CPU build of PyTorch comes back:

```text
uv run --no-group cpu --group cuda motion-train --resume runs/<name>
```

While a CUDA run trains, run no plain `uv run` in that checkout: it puts the CPU build back (on
Windows it can leave PyTorch half replaced). Use `uv run --no-sync …` or another worktree.

## Config

A TOML file. An unknown key, a missing key, or a value of the wrong type or range is an error that
names the key. Nothing has a hidden default except `device`.

| Key | Meaning |
|---|---|
| `name` | Name of the run and its folder `runs/<name>`: `a-z`, `0-9`, `-`, `_` |
| `seed` | Seed of the run, 0 to 2**63 - 1; every segment's seed is derived from it |
| `device` | `"cpu"` (default), `"cuda"` or `"mps"` for networks and update; environments run on the CPU. A device that is not available is an error |
| `torch_threads` | Number of PyTorch threads |
| `[env] factory` | `"module:function"`, called as `function(num_envs=…, **args)`; returns the vector environment |
| `[env] num_envs` | Number of environments |
| `[env.args]` | Keyword arguments for the factory; write the table even when it is empty |
| `[train] iterations` | Iterations in all; a multiple of `checkpoint_every` |
| `[train] steps_per_env` | Steps of every environment per iteration |
| `[train] checkpoint_every` | Iterations per segment; a checkpoint ends each one |
| `[train] reward_scale` | Multiplies rewards for learning only; the log shows returns without it |
| `[ppo] gamma` | Discount |
| `[ppo] lam` | GAE lambda |
| `[ppo] clip` | Clip range of the policy ratio |
| `[ppo] epochs` | Epochs per update |
| `[ppo] minibatches` | Minibatches per epoch |
| `[ppo] learning_rate` | Start of the learning rate, which adapts to `desired_kl` |
| `[ppo] desired_kl` | KL divergence the learning rate aims at |
| `[ppo] entropy_coef` | Weight of the entropy bonus |
| `[ppo] value_coef` | Weight of the value loss |
| `[ppo] max_grad_norm` | Gradient clipping |
| `[network] hidden` | Sizes of the hidden layers, the same for policy and critic (each with its own weights) |
| `[network] activation` | Activation function, for example `"elu"` |
| `[curriculum] levels` | Optional table, see "Curriculum". Number of levels, at least 1 |
| `[curriculum] success` | Share of time-outs among the episodes of a segment that passes a level, 0 to 1 |

`tests/trainer/support/pendulum.toml` is a complete example. Its factory is in the same folder,
which has to be on `PYTHONPATH`:

```text
PYTHONPATH=tests/trainer/support uv run motion-train tests/trainer/support/pendulum.toml
```

In PowerShell:

```text
$env:PYTHONPATH = "tests/trainer/support"
uv run motion-train tests/trainer/support/pendulum.toml
```

## What an environment must offer

`factory` must be importable: from an installed package or from a folder on `PYTHONPATH`.
`motion-train` does not add the working folder.

`reset(seed=…)` must bring every environment to a state that depends only on the seed and the
factory's arguments. The level of a `[curriculum]` is kept in the checkpoint (`curriculum.json`);
anything else that an environment keeps across resets is not in a checkpoint and is lost on
resume.

- A `gymnasium.vector.VectorEnv` whose observation space is a `Box` of one dimension per
  environment and whose action space is `Box(-1, 1)`. Mapping -1..1 to units is the
  environment's job.
- Autoreset mode `SAME_STEP`.
- `layout_json`: the text of the layout, required. Its sizes must add up to the two spaces. It is
  stored unchanged in every checkpoint.
- `physics_json`: the text of the physics settings; may be missing or `None` when there is no
  Rapier world. It is never parsed, and stored unchanged when present.
- `infos["final_obs"]` with the mask `infos["_final_obs"]` for episodes that end: a float array
  `[N, obs]`, or an object array with one entry per environment. A time-out uses it as the value
  of the last state.
- Optional: `reward_terms` (names) with `infos["reward_terms"]`; the log then holds their means.

An observation, final observation or reward that is not finite stops the run with an error that
names the iteration, the environment and the term of the layout.

## Run folder

```text
runs/<name>/
  config.toml          as given, byte for byte
  run.json             name, seed, device, and `starts`
  log.jsonl            one line per iteration
  tensorboard/         the same numbers
  checkpoints/000200/
    state.pt           networks, normaliser, optimiser, iteration
    policy.onnx        raw observations [batch, obs] to actions [batch, actions] in -1..1
    layout.json        unchanged from the environment
    physics.json       unchanged; missing when there is no Rapier world
    curriculum.json    only in a run with a `[curriculum]` table: level, success, episodes, passed
```

`starts` has one entry per start of the run, the new run and every resume: `time`,
`first_iteration`, `iterations` (the total it aimed at), `command`, `commit`, `dirty` (whether
tracked files had changes) and `versions`.

Every checkpoint folder is complete and can be copied and played. It is written as `000200.tmp` and
renamed, so it is whole or absent; a leftover `.tmp` folder is removed by the next start.
A new run folder is made the same way, as `<name>.tmp`.

## Curriculum

An optional table gives a run levels that rise with its success:

```toml
[curriculum]
levels = 12
success = 0.9
```

The factory then gets two more keyword arguments, `level` (from 1) and `levels`; `level` and
`levels` in `[env.args]` beside the table are an error. The trainer does not know what a level
means. The level changes only at a checkpoint, where all environments are reset anyway:

- The **success** of a segment is the share of `timed_out` among all episodes that ended in it.
  Episodes that the checkpoint cuts off do not count. It is `null` when no episode ended.
- A level is **passed** when the success is at least `success` and at least `num_envs` episodes
  ended. The next segment then plays the next level; the level never falls, and the last one stays.
- Environments are built anew, the old one closed first, only when the level changes. The new one
  must have the same layout, reward terms and physics settings, or the run stops and says which
  differs.
- `curriculum.json` in each checkpoint holds `level`, `success`, `episodes` and `passed` of the
  segment that the checkpoint ends. Each line of `log.jsonl` has `level` (after `mean_length`).
- A resumed run takes its level from the newest checkpoint's `curriculum.json` alone. A checkpoint
  without it, with one that cannot be read, or with a level above `levels` is refused.

## Resume

A run consists of segments of `checkpoint_every` iterations. Every segment starts the same way,
also in a run that was never interrupted: its seed is derived from the run seed and the segment's
first iteration, and **all environments are reset**. So a checkpoint holds no random state and no
state of the environments.

- On the CPU, a resumed run equals the uninterrupted one bit for bit, on the same machine with the
  same `torch_threads`, if the environment resets as described above.
- On CUDA and MPS, the run goes on from the same state with the same seeds, but equal bits are not
  promised.
- Log lines after the checkpoint are removed on resume.
- Do not resume a run that is still training: both would write the same files.
- Refused: an environment with another layout or other physics settings, and `--iterations` that
  is not a multiple of `checkpoint_every`. Another commit or other versions of PyTorch or rsl_rl
  are a warning.

**Choose `checkpoint_every × steps_per_env` so that a segment covers several episode lengths.**
Segments restart all episodes, which then begin together; with long episodes and short segments
the data would favour the start of an episode.

## Tests

```text
uv run --locked pytest tests/trainer                      # with the smoke test
uv run --locked pytest tests/trainer/test_gpu.py --needs mps     # or --needs cuda
uv run --locked pytest tests/trainer/test_smoke.py --log-cli-level=INFO     # shows its numbers
uv run --locked python tests/trainer/make_fixture.py      # rewrite the stored policy
```
