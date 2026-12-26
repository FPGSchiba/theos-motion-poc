# P09 · Standing task — phase spec

Status: accepted when Jann merges this file · 26 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P09; result question R2, §4
Decision: `docs/decisions/0015-tasks-training-and-evaluation.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming. **(call)** is a choice of this spec that
he has not seen; correct it in the review.

## 1. Goal

The human doll learns, with PPO inside Rapier and without any helper, to stay on its feet while it
is shoved, on bodies and ground that change from episode to episode. Two commands give Jann the full
run and the numbers of R2: does PPO learn inside Rapier, and how fast does it train?

The phase also lays the ground the later tasks build on: a crate for tasks, with the randomisation,
the shoves, the control delay and the body observation as shared parts, and the commands
`motion train <task>` and `motion eval <task>`.

**Not in this phase:** clips and imitation (P10), the helper (P10 starts it from P08's setting),
bumpy ground, getting up after a fall, a separate input for the critic, noise on observations,
recurrent networks, recording episodes in the middle of a training run (decision 0010).

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-09 Standing task**
- MP-09.1 A task with reward, termination and randomisation (friction 0.4–1.2, mass ±15 %, motor
  strength ±15 %, control delay 0–33 ms, shoves of 0.3–1.5 m/s every 3–8 s) trains through P05 and
  P06 with no helper.
- MP-09.2 A smoke run of under 15 minutes shows a rising return in CI.
- MP-09.3 `motion train standing` and `motion eval standing` are the commands for Jann's full run and
  write the measures of R2.

R2 (umbrella §4): survives 95 of 100 shove episodes of 30 s without a helper; throughput in steps
per second recorded. Nothing here changes that limit.

## 3. State of the art

Checked on 26 Dec 2026. Sources are listed at the end of the section.

| Part | What exists | Rebuilding? Still the state of the art? | Choice |
|---|---|---|---|
| Task: observation, action, reward, termination | IsaacLab's velocity task with the H1 settings (BSD-3, v3.1.0, Dec 2026), MuJoCo Playground's G1 tasks (Apache-2.0, v1.1.1, Dec 2026), unitree_rl_gym G1 (BSD-3, 2025), HumanoidBench `stand` (MIT, 2025) | All are tied to their simulators (Isaac Sim, MJX, MuJoCo), so none can step a Rapier doll. The recipe is the same everywhere and current: gravity in the body frame, angular velocity, joint angles and velocities, the last action; actions as PD targets around a default pose, scaled by 0.25–0.5 rad; reward of alive or fall penalty, uprightness, height, small regularisers; end on a contact of the trunk | Custom Rust task in `motion-tasks` that copies that recipe (§5.3–§5.5) |
| Randomisation | IsaacLab events (`randomize_rigid_body_material`, `randomize_rigid_body_mass`, `randomize_actuator_gains`, `push_by_setting_velocity`), `DelayedPDActuatorCfg` for delay; Playground's `randomize.py` | Same reason: bound to their simulators. Our ranges are about those of Playground's and Unitree's G1 (pushes up to 1.5–2 m/s every 5–10 s). Delay is everywhere a queue of targets a whole number of physics steps long, drawn per episode. Pushes are mostly a change of the root's velocity; our choice is a force over 0.1 s, as P08 (§4.4) | Custom, from the base body and scene, as the P01 spec §6.9 prescribes |
| PPO | rsl_rl 6.1.0 behind our loop (P06, decision 0011) | Used as it is. IsaacLab's H1 flat settings: networks 128-128-128 ELU, adaptive learning rate from 1e-3 with `desired_kl` 0.01, entropy 0.01, clip 0.2, 5 epochs, 4 minibatches, γ 0.99, λ 0.95, 24 steps per environment | P06's trainer, with those settings as the starting config (§5.7) |
| Vector environment from Rust | `motion-bridge` (P05) | Exists | Used: one line in `tasks.rs` |
| Rust RL environment crates | `rlevo-environments` 0.6.1 (Apache-2.0, Nov 2026, Gymnasium's MuJoCo tasks ported to rapier3d 0.32), `gymnasium` (gymnasium_rs) 0.1.0, `rl-traits`, `bevy-gym`, `bevy_rl`; `border` (GPL, ruled out) | None fits better than P05's bridge: other Rapier versions, Burn or Bevy, small communities. `rlevo`'s notes on Rapier motors are worth reading, not depending on | None |
| Playing the policy in Rust | `motion-policy` with `tract` (P06) | Exists; checks layout and physics | Used by `motion eval` |
| Starting the trainer from Rust | `process-wrap` 11.1.0 (watchexec, Apache-2.0 OR MIT, released 9 Dec 2026; replaces `command-group` 5.0.1, last released 2023) | Std `Command` stops only the direct child, not the Python under `uv`. **Probe:** on Windows 11 with Rust 1.99.1, `CommandWrap` with `JobObject` and `KillOnDrop` started `uv run python …`, and `start_kill` with `wait` stopped the whole tree | `process-wrap` with `JobObject` on Windows and `ProcessGroup` elsewhere |
| Fall rule | `motion_metrics::fall` (P07) | Exists; P07 meant it to end episodes, so that training and measuring agree | Used as the termination |
| Shoves of a scene | `motion_drive::Shoves` (P08) | Exists: turns a scene's shoves into the pushes of a step | Used |
| Joint angles | `motion_formats::angles::joint_angles` (P01) | Exists | Used. Joint velocities need a few lines of their own (§5.3) |

What none of the sources gives is a step count for standing under shoves. Whole humanoid locomotion
takes 50 to 200 million steps in them; standing is easier. On the CPU, the smoke run of §5.8 can
only show a rising return, not a finished policy.

**Sources:** github.com/isaac-sim/IsaacLab (`isaaclab_tasks/core/velocity/velocity_env_cfg.py`,
`core/velocity/config/h1/`, `isaaclab/envs/mdp/events.py`, `isaaclab/actuators/actuator_pd_cfg.py`);
github.com/google-deepmind/mujoco_playground (`_src/locomotion/g1/joystick.py`, `randomize.py`,
`config/locomotion_params.py`, `_src/rl/rsl_rl/`); github.com/unitreerobotics/unitree_rl_gym
(`legged_gym/envs/g1/g1_config.py`); github.com/carlosferrazza/humanoid-bench; github.com/leggedrobotics/rsl_rl;
arXiv 2502.12152 (HumanUP) and github.com/Sage-PhysicalAI/HoST, both about getting up and only background;
arXiv 2603.08619 and 2604.22911 (push recovery with privileged critics, abstracts only);
crates.io: `rlevo-environments`, `process-wrap`, `command-group`.

## 4. Architecture

Every choice of this section was laid out with its options and chosen by Jann **(Jann)**. Decision
0015 records the ones that bind P10 and P12.

### 4.1 Where the task lives

| Option | Trade-off |
|---|---|
| **A new crate `motion-tasks`** with shared parts and one module per task | P10 and P12 each add one module and one line; one crate compiles every task |
| One crate per task (`motion-standing`) | Cleaner borders, but P10 would depend on P09's crate for the shared parts or move them out later |
| Inside `motion-drive` | Fewest crates, but mixes driving a clip without learning with learning tasks |

Chosen: **`motion-tasks`**.

### 4.2 How `motion train standing` reaches the trainer

| Option | Trade-off |
|---|---|
| **The Rust command starts `uv run motion-train …` as a child** | One command for Jann; Python stays the only trainer; the whole process tree is stopped with the command |
| A named preset of the Python command only | Less code, but no Rust command `motion train standing` |
| Python embedded in Rust (PyO3) | One process, but the CLI build depends on a Python installation; fragile on Windows |

Chosen: **the child process**.

### 4.3 Where `motion eval standing` plays the policy

| Option | Trade-off |
|---|---|
| **Rust, in one process**: `motion-policy` plays the exported ONNX, the same task code steps the doll | Deterministic, no Python, episodes can be recorded, the same path the engine takes later |
| Python through the bridge with PyTorch | Reuses the trainer, but plays the PyTorch network instead of the exported one, and cannot record episodes (decision 0010) |

Chosen: **Rust**.

### 4.4 Where the task's settings are held

| Option | Trade-off |
|---|---|
| **Inline in the training config** (`[env.args.settings]`), turned into the task's config text by the factory | The trainer copies `config.toml` into the run folder byte for byte (P06 §6.1), so the run folder holds every setting and `motion eval` reads them from there |
| A separate RON file named in the config | Readable alone, but not in the run folder unless the trainer copies it; an edit after training changes the evaluation silently |
| Constants in Rust | Nothing to parse, but every change is a code change and the run folder does not show it |

Chosen: **inline in the training config**.

### 4.5 Further choices

| Question | Options | Chosen |
|---|---|---|
| Where the smoke run of MP-09.2 runs | **a pytest in the gate's `python` check, as P06's MP-06.2** · a CI job of its own, started by paths (a protected `.github` change, and a path list that must grow: decision 0010 turned those down) · a nightly run (not "in CI" for a pull request) | **pytest (Jann)** |
| How a shove of 0.3–1.5 m/s is applied | **a horizontal force on the chest for 0.1 s, as P08's fixed scenes** · a change of every part's velocity in one step, as IsaacLab (needs a new API of the simulation and a new scene version, and differs from the shoves of R3) | **force (Jann)** |
| Bodies and ground of R2's 100 episodes | **drawn from the training ranges, with seeds training never uses** · the plain body file with only shoves varied · both, with the verdict on the randomised set | **training ranges (Jann)** |
| Which throughput R2 records | **training (from the run's log) and evaluation** · training only · a separate bench like P05's | **both (Jann)** |

## 5. Design

```text
configs/standing.toml ──> motion train standing ──(child: uv run motion-train)──> runs/<name>/
   [env.args.settings]                                                              config.toml
          │                                                                         log.jsonl
          ▼                                                                         checkpoints/N/
motion_bridge.make_task ──JSON──> motion-tasks::standing ──> motion-sim World          policy.onnx
                                    │ randomise, shoves, delay, observe, reward
                                    ▼
                     motion eval standing --run runs/<name> ──> motion-policy (tract)
                                    │                         ──> episodes (optional)
                                    ▼
                         docs/results/r2.json (question R2)
```

### 5.1 The crate `motion-tasks`

```text
crates/motion-tasks/src/
  lib.rs             the tasks and the shared parts
  randomise.rs       base body + ranges + generator -> concrete Body; friction of ground and parts
  shoves.rs          the shove schedule of an episode -> scene `shoves`
  delay.rs           a queue of motor targets, 0 or more steps long
  observe.rs         body terms of an observation: gravity, velocities, height, joint angles and velocities
  ranges.rs          a range `[low, high]` with its checks and its draw
  standing.rs        the standing environment: settings, layout, reset, step
  standing/
    settings.rs      the settings of §5.6, read from the config text (serde, unknown keys refused)
    reward.rs        the reward terms of §5.5, one function per term
    layout.rs        the layout `standing` (§5.3), exported to `layouts/`
```

- The shared parts know nothing of standing. A new task is one module and one line in
  `crates/motion-bridge/src/tasks.rs` **(Jann)**; reward terms are one function and one line in the
  task's list (engineering directive 1).
- The random generator is `rand_chacha::ChaCha8Rng` (with `rand` for the draws; no workspace crate
  uses a generator yet, the ground's SplitMix64 is fixed by the scene contract), seeded with the
  episode seed **(call)**. Every draw comes from it, in a fixed
  order, so `reset(seed)` alone decides the episode (P05's `Environment`).
- The environment implements `motion_env::Environment` and passes `conformance::check`. Besides the
  trait, the concrete type gives `motion eval` the episode's header (body, scene, physics,
  conditions) and the last `Step`, so episodes can be recorded without changing the trait.

### 5.2 An episode

At `reset(seed)` the task builds one concrete `Body` and one concrete `Scene` from the base body,
its settings and the seed, validates both, and builds a new `World` (a world has no reset, Rapier
issue #1053). Nothing is written to disk (P01 spec §6.9).

- **Body:** `bodies/human.body.ron`. Every part's mass is multiplied by its own factor from
  0.85–1.15. Every motor axis has its own factor from 0.85–1.15, which multiplies its
  `stiffness`, `damping` and `max_torque` **(call)**.
- **Friction:** one value from 0.4–1.2 per episode, set on the ground **and** on every part, so that
  every contact has exactly that value (Rapier takes the mean of the two sides, P01 spec §6.1)
  **(call)**.
- **Scene:** named `standing`, `body` the base body's path, flat ground, start `Rest` at (0, 0) with
  yaw 0, no clips, no helper, `steps` the episode's length, `seed` the episode seed. The scene names
  the body file; the episode header holds the randomised body itself.
- **Shoves:** the first starts 3–8 s after the start, each further one 3–8 s after the start of the
  one before, as long as it starts before the end. Each has a speed `Δv` from 0.3–1.5 m/s and a
  direction evenly spread over the horizontal circle, and pushes `chest` for 6 steps (0.1 s) with
  `F = M · Δv / (6 · dt)`, where `M` is the mass of this episode's body. Part and step count are
  fixed, not settings, as in P08's fixed scenes. Applied through
  `motion_drive::Shoves`, so they are in the scene and in every recording **(Jann)**.
- **Control delay:** a whole number of steps from {0, 1, 2}, evenly drawn: 0, 16.7 or 33.3 ms at
  1/60 s. Two steps are the AC's 33 ms at 60 Hz, so the settings allow at most 2 **(call)**. It is no key of a body or a scene, so a recording holds it in the header's
  `conditions` as `control_delay_steps` (episode contract).
- **Length:** 20 s (1200 steps) in training, 30 s (1800 steps) in the evaluation; at the end the
  episode is `Truncated`.
- **End:** `Terminated` when P07's fall rule (`motion_metrics::fall`) says the step is a fall (pelvis,
  chest or head on the ground, or the pelvis below half its rest height), or when a state is not
  finite or a part is further than 100 m from the origin. The observation and the rewards of that
  step are then written finite (P05 spec §5.6) **(call for the 100 m)**.
- **No helper**, in any step: the controls' helper is always `NO_HELPER` (MP-09.1).

### 5.3 Observation and action: layout `standing`, version 1

The policy acts in every physics step, at 60 Hz **(call)**: the step is already as long as the
control step of the sources (50 Hz).

| Observation term | Size | Unit | What |
|---|---|---|---|
| `gravity` | 3 | 1 | the direction of gravity in the pelvis frame |
| `pelvis_angular_velocity` | 3 | rad/s | in the pelvis frame |
| `pelvis_velocity` | 3 | m/s | in the pelvis frame |
| `pelvis_height` | 1 | m | above the ground |
| `joint_angles` | 32 | rad | every motor axis, in axis-list order (`joint_angles` of P01) |
| `joint_velocities` | 32 | rad/s | child's minus parent's angular velocity, in the joint's frame, along each axis |
| `last_action` | 32 | rad | the targets the policy gave last, before the delay; 0 after `reset` |

106 numbers. No noise is added **(call)**.

| Action term | Size | Unit | What |
|---|---|---|---|
| `targets` | 32 | rad | the target angle of every motor axis, relative to the rest pose (where every angle is 0). `low`/`high` are ±0.5 rad, cut to the axis's limits |

0.5 rad is a constant of layout version 1, not a setting: another value is another layout and needs
a new `layout_version` (layout contract), and `motion-policy` refuses a policy of another layout.
Ranges cut at a limit are lopsided (a knee has 0 to 0.5 rad), so the policy's output 0 is the middle
of the range, not always the rest pose; that is intended. The target velocities are 0. Targets go through the delay queue before they reach the world.
`layouts/standing.v1.json` is exported and checked with `check_exported` (layout contract).

### 5.4 One step

1. Push the action's targets into the delay queue; take the targets that are due (the rest pose
   while the queue is filling).
2. Controls: those targets, `NO_HELPER`, the pushes of this step from `motion_drive::Shoves`.
3. `World::step`.
4. Fall rule, finiteness and distance; the outcome.
5. The observation of §5.3 and one reward per term of §5.5.

### 5.5 Reward

One named term per row, each a function of the step (P05: `reward_terms`; the trainer logs each
term's mean). The weights are settings (§5.6). Each element of `rewards` is already `weight × value`, because the
batch adds the terms up as they are (`motion-env`, `slot.rs`) and the trainer logs each term's mean.
These are the starting values **(call)**:

| Term | Per step | Weight |
|---|---|---|
| `alive` | 1 | 1.0 |
| `upright` | `-(1 - cos θ)`, θ the tilt of the chest from vertical | 2.0 |
| `height` | `-|h - h_rest|`, the pelvis height against its rest height | 2.0 |
| `still` | `-|v_xz|²`, the pelvis's horizontal speed | 0.1 |
| `pose` | `-Σ angle²` over all axes | 0.05 |
| `action_rate` | `-Σ (a_t - a_{t-1})²` over the targets | 0.01 |
| `fall` | `-1` in the step that is `Terminated`, else 0 | 50.0 |

The weights may be set from the build's probes before Jann's full run; the values used and why go
into the PR. Once the full run has started, nothing of the task changes for R2 (`CLAUDE.md`, hard
rule 8).

### 5.6 Settings

`[env.args.settings]` of the training config; every key is required, an unknown key is an error
that names it, ranges need `low ≤ high` and finite values within the AC's ranges **(call)**.

| Key | Value of `configs/standing.toml` |
|---|---|
| `body` | `"bodies/human.body.ron"` (read once by the factory) |
| `episode_seconds` | 20 |
| `friction` | `[0.4, 1.2]` |
| `mass_scale` | `[0.85, 1.15]` |
| `motor_scale` | `[0.85, 1.15]` |
| `delay_steps` | `[0, 2]` |
| `shove_speed` | `[0.3, 1.5]` (m/s) |
| `shove_interval` | `[3.0, 8.0]` (s) |
| `[env.args.settings.reward]` | the weights of §5.5 |

The settings are read by one Rust type, from JSON in training and from the run folder's TOML in
`motion eval`; a test parses `configs/standing.toml` both ways and compares the results.

The ranges of the AC are the limits a range may take: a narrower range is allowed (the smoke run
uses the full ones), a wider one is refused, so that no run trains on something MP-09.1 does not
name **(call)**.

**Factory.** `motion_bridge.make_task(num_envs, task, settings, threads=None)` is added beside
`make`: it writes `settings` as JSON and calls `make(task, num_envs, config, threads)`. The config
then reads `factory = "motion_bridge:make_task"` and `[env.args] task = "standing"`. The body path
is relative to the working folder, the repository root, as with every command.

### 5.7 `motion train standing`

```text
motion train standing [--config configs/standing.toml] [--resume runs/<name>] [--iterations N] [--cuda]
```

- Runs `uv run --locked motion-train <config>` (or `--resume runs/<name>`, and `--iterations N`
  only with `--resume`, as `motion-train` requires) from the current folder, the repository root.
  `--cuda` adds `--no-group cpu --group cuda` (P06 README) and only switches the PyTorch build: the
  device is the config's `device` key, which `configs/standing.toml` leaves at `"cpu"`; a CUDA run
  uses a copy of the config with `device = "cuda"`. Output goes straight through; the exit code is
  the child's.
- The program it starts is one value of the command's code, so a test can start a stand-in program
  in its place (§7).
- The child runs under `process-wrap`: a job object on Windows, a process group elsewhere, killed on
  drop, so Ctrl+C or an error stops `uv`, Python and its threads together (`CLAUDE.md`, Windows).
- A task name is one line in the command's list of tasks with its default config; an unknown name
  lists the known ones.
- `configs/standing.toml` is the config of Jann's full run. Its PPO settings start from IsaacLab's
  H1 flat values (§3): 1024 environments, 24 steps per environment, networks 128-128-128 ELU,
  learning rate 1e-3 with `desired_kl` 0.01, entropy 0.01, clip 0.2, 5 epochs, 4 minibatches, γ 0.99,
  λ 0.95, `max_grad_norm` 1.0, `value_coef` 1.0, `reward_scale` 1.0, `torch_threads` 4. `checkpoint_every` is at least four episode lengths (decision 0011:
  every checkpoint cuts off the running episodes): 200 iterations of 24 steps is 4800 steps, four
  episodes of 1200. `iterations` is a multiple of `checkpoint_every` (P06's config
  rule); the number comes from the smoke run's speed and goes with the command into "Runs for Jann"
  **(call)**.

### 5.8 The smoke run (MP-09.2)

A pytest in `tests/tasks/`, in the gate's `python` check like P06's MP-06.2 **(Jann)**. It trains the
standing task through `motion_bridge.make_task` and P06's `cli.main` with `tests/tasks/standing-smoke.toml`:
the settings of §5.6 with full ranges, 128 environments, 24 steps per environment, networks 64-64,
one PyTorch thread **(call)**.

**Passes when (call; these are the limits Jann sets in the review):**

- the whole test takes at most **12 minutes** (the AC's 15 minus building and margin). The test
  checks it itself, on every machine that runs it: CI's Linux job, the `platforms` jobs and a local
  `cargo xtask gate` (same verdicts everywhere, MP-00.3);
- the run is one segment (`checkpoint_every` = `iterations`), so no checkpoint cuts episodes off;
- of the iterations in `log.jsonl` whose `mean_return` is not `null` (some episode ended in them),
  there are at least 20, and the mean return of the last 10 of them is at least **50 higher** than
  that of the first 10. A difference, not a ratio, because returns can be negative (a fall costs
  50); 50 is about 50 more steps standing; and
- over the same iterations, the mean episode length of the last 10 is at least **30 steps** (0.5 s)
  longer than that of the first 10.

The build probes these settings on CI with eight seeds before it fixes the number of iterations,
as P06 did, and reports the spread. If no setting meets the limits, the build stops and asks Jann
(`CLAUDE.md`, "When to stop"); it does not lower them.

### 5.9 `motion eval standing`

```text
motion eval standing --run runs/<name> [--checkpoint <iteration>] [--episodes 100] [--seconds 30]
                     [--seed 9000] [--threads N] [--record <folder>] --out docs/results/r2.json
```

1. Reads `runs/<name>/config.toml` (the copy the trainer made) for the task's settings, and
   `log.jsonl` and `run.json` for the training throughput. The checkpoint is the newest unless one
   is named.
2. Loads the checkpoint with `motion-policy`, which refuses another layout or physics settings other
   than `settings::standard()` (engineering directive 6).
3. Plays `--episodes` episodes of `--seconds` with the task's ranges **(Jann)**: episode `i` has the
   seed `episode_seed(seed, 0, i)` of `motion-env`, with `--seed` 9000 by default **(call)**.
   Training's episodes use `episode_seed(segment_seed, environment, episode)`, where each segment
   seed is a 64-bit output of NumPy's `SeedSequence` (P06), so an evaluation episode equals a
   training episode only by a chance of about 2^-64 per segment; nothing checks it. The policy's output (the mean of its distribution) goes through
   `scale_action` of `motion-env` into the task. Episodes run in parallel on `--threads` threads;
   each is decided by its seed alone, so the result does not depend on the thread count.
4. With `--record`, every episode is written as an episode file (`motion-record`) with the header
   of §5.1, so `motion replay` shows it and P07's metrics can read it.
5. Writes a results file (contract `results`, `question: "R2"`) with the physics settings, all
   episode seeds and these values **(call for the names)**:

| Name | Unit | What |
|---|---|---|
| `episodes` | count | episodes played |
| `survived` | count | episodes that reached their end without a fall |
| `falls` | count | episodes that ended by the fall rule |
| `broken` | count | episodes that ended with a state not finite or a part beyond 100 m; not survived |
| `mean_seconds_standing` | s | mean time until the end or the fall |
| `eval_steps_per_second` | steps/s | physics and policy steps of the evaluation over its wall time, with `threads` |
| `train_steps_per_second` | steps/s | environment steps of the whole run over the seconds of collecting and learning |
| `train_collect_steps_per_second` | steps/s | the same over the seconds of collecting only |
| `train_env_steps` | count | environment steps of the run up to the checkpoint |

Every value has the conditions `task`, `run`, `checkpoint`; `eval_steps_per_second` also
`threads`; the training values also `num_envs`, `device` and `torch_threads`, read from the run
folder's `config.toml`. `survived ≥ 95` of 100 is R2's limit; the file holds the numbers and
P11 states the verdict. An existing `--out` is not overwritten.

## 6. Contracts

**Used, as written:** `body`, `scene` (version 2), `layout`, `episode`, `results`.
**Changes needed:** none. The randomised body and scene are ordinary concrete files in a recording's
header; the delay is a condition.

## 7. How each criterion is proven

| AC | Tests |
|---|---|
| MP-09.1 | `conformance::check` on the standing task. Each draw stays in its range and covers it (many seeds); one seed gives the same body, scene, delay and shoves twice, two seeds differ. Friction: the ground and every part of the built body carry the drawn value, which with Rapier's mean gives every contact that value. Mass and motors: the built body has the scaled values. Delay: with k steps, a target reaches the world k steps later. Shoves: the schedule keeps 3–8 s gaps; on ground of friction 0, the whole body's horizontal momentum `Σ mᵢ vᵢ` changes by `M · Δv` over a shove (tolerance). The helper is zero in every step. The rest pose without action falls and ends `Terminated`; a non-finite state ends `Terminated` with finite numbers. Each reward term on a hand-built state. Settings: an unknown key, a missing key and a range wider than the AC are refused, by name. A pytest trains a few iterations through `make_task` and P06's trainer and finds the checkpoint folder with `layouts/standing` and the physics of `standard()` |
| MP-09.2 | The smoke test of §5.8 |
| MP-09.3 | Rust tests: an unknown task is refused with the list; with a stand-in program that starts a grandchild and waits, stopping the command stops both; flags reach the child as §5.7 says. `motion eval standing` on a run folder made in the test (or a committed synthetic checkpoint fixture of layout `standing`, marked synthetic in its folder) writes a results file that `results::load` accepts, with the values of §5.9; the same seed gives the same numbers with 1 and 4 threads; a checkpoint with other physics is refused; `--record` writes episodes that load and replay; an existing `--out` is kept. Pytest, where `uv` exists (CI's `test` job has none): the built `motion train standing` with a tiny config starts the trainer and leaves a run folder, and `motion eval standing` reads it |

## 8. Interfaces for other phases

| Phase | Uses |
|---|---|
| P10 | `motion-tasks`: `randomise`, `shoves`, `delay`, `observe`, `ranges`; a new module `imitation` and one line in the bridge's tasks and in `motion train`/`motion eval`; the settings-in-config pattern and `make_task` |
| P11 | `docs/results/r2.json` and its names (§5.9) |
| P12 | the same as P10 for `strike` |

## 9. Risks

| Risk | Answer |
|---|---|
| The doll cannot learn to stand: straight legs in the rest pose, motors softer than the file (decision 0014) | A bad R2 is an answer (umbrella §1.1). The smoke run only needs a rising return; the reward weights may be set from probes before the full run |
| Building a `World` at every reset is slow | Episodes are 1200 steps long, so one build per 1200 steps; the smoke run measures it, and the log separates collecting from learning |
| The smoke test is slow on a 4-core CI runner, and every code PR waits for it | Small networks, 128 environments, the bridge built optimised; the 12-minute limit is checked in the test itself |
| A shove as force depends on the body's mass, the umbrella's unit is a speed | `F = M · Δv / 0.1 s` with this episode's mass; a test checks the change of speed |
| Every checkpoint cuts episodes off (decision 0011) | Checkpoints at least four episode lengths apart |
| Eval and training read the settings differently | Both parse the same `[env.args.settings]` with the same Rust type |

## 10. Review Focus

- The draws: order and seeding (`reset(seed)` alone decides), ranges at their ends, delay 0 and 2,
  the first shove and the last one near the end of the episode.
- Friction on both sides of every contact; mass and motor factors reaching the world.
- The fall rule as termination, the non-finite path, and that no helper ever acts.
- Joint velocities: frame and sign against `joint_angles`.
- `last_action` and the delay queue after `reset`.
- `motion train`: the child tree stopped on Windows; flags passed through; exit code.
- `motion eval`: the same numbers for any thread count; seeds disjoint from training; the throughput
  read from the log matches the run up to the chosen checkpoint.
- The smoke test's limits checked in the test, not only in CI's timeout.

## 11. Left to the plan

The order of the tasks, the file names of the tests, the exact iteration counts of the smoke run and
of the full run (from probes), how threads are split in `motion eval`.
