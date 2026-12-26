# P10 · Imitation — phase spec

Status: accepted when Jann merges this file · 26 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P10; result question R3, §4
Decision: `docs/decisions/0016-imitation-and-its-curriculum.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming. **(shown)** is a proposal he was shown
there and did not object to. **(call)** is a choice of this spec that he has not seen; correct it in
the review.

## 1. Goal

The human doll learns, with PPO inside Rapier, to follow the walk clip on flat ground, on bumps and
under shoves, while the helper that carries it is taken away step by step. Two commands give Jann the
full run and the numbers of R3: does learning beat the same body without learning (P08)?

**Not in this phase:** a punch or any clip but the walk in training, bodies other than the human,
inputs that see the ground, a separate input for the critic, noise on observations, the comparison
report and the verdicts (P11), and any change to the clip.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-10 Imitation**
- MP-10.1 A tracking task on the walk clip: reward for pose, velocity, end effectors and root, with
  a cost for helper force; the helper starts at the best P08 setting.
- MP-10.2 A curriculum moves from flat ground to bumps to shoves, by success.
- MP-10.3 `motion train imitation` and `motion eval imitation` are the commands for Jann's full run
  and write the measures of R3 on the same fixed scenes as P08.

The limits of R3 are in the umbrella, §4. Nothing here changes them.

## 3. State of the art

Checked on 26 Dec 2026. Where only an abstract or a summary was read, the table says so.

| Part | What exists | Rebuilding? Still the state of the art? | Choice |
|---|---|---|---|
| Tracking task | [BeyondMimic](https://arxiv.org/abs/2508.08241) and its code [whole_body_tracking](https://github.com/HybridRobotics/whole_body_tracking) (MIT, last push Oct 2026); its port in [mjlab](https://github.com/mujocolab/mjlab) (Apache-2.0, v1.6.2, 22 Dec 2026), whose `tracking_env_cfg.py` and `rl_cfg.py` were read; [ProtoMotions](https://github.com/NVlabs/ProtoMotions) (Apache-2.0, Dec 2026); [MimicKit](https://github.com/xbpeng/MimicKit) (Apache-2.0, Dec 2026) | All are tied to other simulators, so none can step a Rapier doll (G2). The recipe is current: rewards `exp(-error²/σ²)` for root position and rotation, body positions, rotations and velocities; small regularisers; a start at a random time of the clip; an early end when the body is far off the clip | Own task in `motion-tasks` that copies the recipe (§5) |
| Action | mjlab: joint targets around a default pose, scaled by 0.5 rad. [RobotDancing](https://arxiv.org/abs/2509.20717) (2025): the clip's angle plus a correction. Its Table I: corrections on selected joints cut the tracking errors by 16 to 20 %, on all joints by less (body position error 109 to 101 mm) | Both are in use | The clip's angle plus a correction (§4.2) |
| Taking help away | [HoST](https://arxiv.org/abs/2502.08378) (2025): an upward force on the base that shrinks as the robot succeeds; without it, success on flat ground fell from 99.5 % to 0 %. [Residual Force Control](https://arxiv.org/abs/2006.07364) (2020) and [Neural Assistive Impulses](https://arxiv.org/abs/2604.05394) (2026): the policy chooses the outside force; the latter has no schedule to remove it | HoST's idea is ours: less help after success. No tool does it for us | P08's helper, its limits scaled by the curriculum (§5.6) |
| Levels by success | legged_gym's terrain curriculum (each environment has its own level); mjlab and IsaacLab curriculum terms | Bound to their environments | About one screen of code in the trainer (§5.7) |
| Clips that do not fit physics | [OmniTrack](https://arxiv.org/abs/2602.23832) (2026, abstract): makes the reference physically possible first | Would change the clip that R3 measures against | Not used; the reward gives the feet room (§3.1, §5.5) |
| Sampling hard parts of a clip more often | BeyondMimic, "critical" for long sequences | Our clip is one cycle of about 1 s | Even sampling |
| PPO, bridge, playing the policy | P06 (rsl_rl 6.1.0), P05, `motion-policy` | Exist | Used |
| Clip targets, helper, shoves | `motion_drive::Driver` (P08) | Exists: fills the controls of a step from a scene | Used by the task as it is |
| Randomisation, delay, observation parts | `motion-tasks` (P09) | Exist | Used |
| Measures | `motion-metrics` (P07) | Exist | Used |

No new crate or Python package is needed, so nothing had to be probed on the toolchain.

### 3.1 What the numbers we have say

- **The helper's start.** The best setting of R1 (`docs/results/r1.json`) is `hip_height` 0.90 m,
  `stiffness` 2000 N/m, 450 N up, 400 N sideways, 400 N·m, with a helper share of 60.9 % on bumps.
  So R3 passes at **30.4 %** or less. That doll does not walk (joint error 17 cm, 1.3 m of sliding
  per footstep), but the setting suits learning: the clip's pelvis moves between 0.88 and 0.95 m, and
  the lift only acts below 0.90 m, so a doll that walks upright hardly gets any.
- **The clip's own feet break R3's sliding limit.** A rough calculation outside the repository, from
  the clip's poses alone, gives about 100 mm of sliding per planted foot, against a limit of 20 mm.
  The feet also dip up to 4 cm into the ground, and while they swing their lowest point is at most 3
  cm above it, on ground of ±5 cm. A foot that scrapes while it swings counts as sliding (P07 spec,
  §5.5). A policy that copies the clip exactly therefore fails; it has to hold its planted feet and
  lift the swinging ones higher than the clip. R3's 5 cm is a mean over all joints, which leaves room
  for that.
- **Speed.** P09 trains 1024 environments at about 15,000 steps per second on the build machine.
  mjlab's default for tracking is 30,000 iterations of 24 steps; with 4096 environments that is about
  3 billion steps, more than two days here. One walk with a good start is far less work than
  their motions, but how much less is not known.

## 4. Architecture

Chosen by Jann on 26 Dec 2026 **(Jann)**.

### 4.1 Where the curriculum keeps its level

| Option | Trade-off |
|---|---|
| **A. One level for the whole run, changed only at a checkpoint (chosen)** | The trainer measures the success since the last checkpoint and builds the environments of the next level. `reset(seed)` still decides an episode alone, a resumed run stays exact, and neither the trait `Environment` nor the bridge changes. One decision per segment, so coarse steps |
| B. The trainer changes the level at any time through `reset(options)` | Finer; changes the bridge and the environment interface, and the level becomes state to save |
| C. Each environment has its own level | Adapts best; breaks the promise of `reset(seed)`, and every checkpoint loses the levels |

### 4.2 What the policy controls

| Option | Trade-off |
|---|---|
| **A. A correction to the clip's joint angles; the helper is P08's spring with limits set by the level (chosen)** | An untrained policy starts near P08's doll. R3 compares the same helper with and without learning |
| B. Whole joint angles, as in P09 | Simpler; the policy has to find walking first |
| C. The policy also steers the helper | Flexible; it can learn to lean on it, and R3 would compare two kinds of helper |

### 4.3 How far the helper goes down

| Option | Trade-off |
|---|---|
| **A. In steps to zero; the result is the last level that was passed (chosen)** | Shows how little help is enough |
| B. Stop at about 40 % of the limits, enough for R3 | Easier to reach, says less |

### 4.4 How "at most 1 fall per 10 minutes" is measured

| Option | Trade-off |
|---|---|
| **A. 40 generated scenes of 30 s (20 minutes) besides the three fixed ones, which must have no fall (chosen)** | Enough time for the number to mean something; P08's best setting runs on the same scenes |
| B. The three fixed scenes only | 1.5 minutes: the same as "no fall at all", on thin evidence |

```text
configs/imitation.toml ─> motion train imitation ─> trainer ── level k ──> make_task ─> imitation
   levels, helper, reward        ▲                                                         │
                                 └── success of the segment ≥ limit: k + 1 <── episodes ───┘

 step:  clip ─ Driver ─> targets + correction (delayed) ─┐
        helper of level k, shoves ───────────────────────┴─> World ─> observation, rewards

 motion eval imitation: newest passed checkpoint ─> ten fixed + 40 generated scenes ─> r3.json
```

## 5. Design

### 5.1 Code

```text
crates/motion-tasks/src/
  imitation.rs          the environment: reset, step; also a reset to a given scene (§5.8)
  imitation/
    settings.rs         the settings of §5.6 (serde, unknown keys refused)
    episode.rs          seed + level -> body, scene, stage, world
    reference.rs        the clip's part poses and velocities at a time
    layout.rs           the layout `imitation` (§5.3)
    reward.rs           the terms of §5.5, one function and one line per term
    lost.rs             the early end of §5.2
```

- A new line in `crates/motion-bridge/src/tasks.rs`, in `motion train` and in `motion eval`
  (decision 0015). `motion-tasks` depends on `motion-drive` already.
- **The task drives through `motion_drive::Driver`.** Its scene holds the clip, the level's helper and
  the shoves; the driver fills the controls as in P08, and the task then adds the correction to the
  targets. So the helper, the clip and the shoves of training are the very ones of R1, and a
  recording's scene tells the whole truth.
- **Reward weights** are a map keyed by the names in `TERMS`, checked for missing and unknown names,
  so that a new term is one function, one line and one weight (P09 left this to P10) **(call)**. The
  standing task is not changed.
- The parts the two tasks share (length checks, making numbers finite, the finite and distance check)
  move out of `standing` into shared modules, without a change of behaviour.

### 5.2 An episode in training

`reset(seed)` draws, in this order, from `ChaCha8Rng` as in P09: the body, the delay, the height of
the ground, its seed, the time in the clip, the shoves. Everything is checked with the validators of
the formats.

- **Body:** P09's `randomise` with the ranges of the settings.
- **Ground:** flat when the drawn height is 0, else bumpy with that height, `cell` 0.25 m and
  `ground_size`. The friction is the drawn one, on both sides of every contact (P09 spec, §5.2).
- **Start:** the pose `Clip`, `yaw` 0, `from` evenly drawn over the clip's cycle. `position` puts the
  middle of the walked path in the middle of the ground. Settings whose path, with 4 m to spare at
  both ends, does not fit the ground are refused **(call)**.
- **Helper:** the settings' helper with its three limits multiplied by the level's factor; springs and
  damping stay. With factor 0 the scene has no helper.
- **Shoves:** P09's schedule on the chest, with the level's speeds; none on a level without shoves.
- **Length:** 20 s (1200 steps), then `Truncated`.
- **End:** `Terminated` by P07's fall rule, by a number that is not finite or a part beyond 100 m, as
  in P09, and also when the doll is **lost** **(call)**: its pelvis is more than 1.0 m from the
  clip's pelvis horizontally, more than 0.30 m below it, or turned more than 1.0 rad away from it.
  mjlab ends an episode at a height error of 0.25 m on flat ground; bumps and shoves get more room.
  The three limits are settings.

### 5.3 Observation and action: layout `imitation`, version 1

60 Hz, as in P09. "Now" is the end of the last step; "next" is the end of the step to come, the time
that P08's motor targets are for.

| Observation term | Size | Unit | What |
|---|---|---|---|
| `gravity` | 3 | 1 | direction of gravity in the pelvis frame |
| `pelvis_angular_velocity` | 3 | rad/s | in the pelvis frame |
| `pelvis_velocity` | 3 | m/s | in the pelvis frame |
| `joint_angles` | 32 | rad | as in `standing` |
| `joint_velocities` | 32 | rad/s | as in `standing` |
| `foot_contacts` | 2 | 1 | 1 when the foot touched the ground in the last step, else 0; 0 after `reset` |
| `last_action` | 32 | rad | the last correction, before the delay; 0 after `reset` |
| `clip_joint_angles` | 32 | rad | the clip, next |
| `clip_joint_velocities` | 32 | rad/s | the clip, next |
| `clip_pelvis_offset` | 3 | m | the clip's pelvis minus the doll's, now, in the doll's pelvis frame |
| `clip_pelvis_rotation` | 6 | 1 | the first two columns of the rotation from the doll's pelvis to the clip's, now |
| `clip_pelvis_velocity` | 3 | m/s | the clip's, now, in the doll's pelvis frame |

183 numbers **(call)**. Nothing in it depends on the place or the heading in the world. The policy
sees neither the ground nor the helper's level: the level is the same for all environments and jumps
at a checkpoint, which would upset the observation's normaliser.

| Action term | Size | Unit | What |
|---|---|---|---|
| `corrections` | 32 | rad | added to the clip's angle of every motor axis; `low`/`high` ±0.5 on every axis |

- The target is `clip angle + correction`. It is kept within the axis's limits, unless the clip's own
  angle lies outside them: then the clip's angle is the bound on that side. So a correction of 0
  always gives P08's target.
- The target velocity stays the clip's (MP-08.1).
- The policy's output 0 is a correction of 0. **A policy that always gives 0, on level 1 with the
  plain body, gives P08's doll bit for bit**; a test proves it.
- **Delay:** the correction goes through P09's delay queue; the clip's targets do not **(call)**. While
  the queue fills, the correction is 0.

### 5.4 One step

1. The driver fills targets, helper and pushes for step `n` from the states at its start.
2. The due correction is added to the targets, as in §5.3.
3. `World::step`.
4. Broken, fallen or lost; the outcome.
5. The clip's part poses and velocities at `(n+1)·dt`; rewards; the observation.

### 5.5 Reward

The value of a tracking term is `exp(-e²/σ²)`, with `e²` the mean of the squared errors over the parts
named. Weights and σ are settings; these are the starting values **(call)**.

| Term | `e` | σ | Weight | In the AC |
|---|---|---|---|---|
| `root_position` | distance of the pelvis to the clip's, in the world | 0.3 m | 0.5 | root |
| `root_rotation` | angle between the two pelvis rotations | 0.4 rad | 0.5 | root |
| `joint_position` | every joint, relative to the pelvis, exactly as P07 §5.6 measures it | 0.15 m | 1.5 | pose |
| `body_rotation` | angle, every part | 0.4 rad | 1.0 | pose |
| `body_velocity` | velocity of every part, in the world | 1.0 m/s | 1.0 | velocity |
| `body_angular_velocity` | angular velocity of every part | 3.14 rad/s | 0.5 | velocity |
| `end_effectors` | hands, and feet **horizontally only**, relative to the pelvis | 0.10 m | 0.5 | end effectors |

| Term | Value | Weight |
|---|---|---|
| `helper_up` | `-max(0, F_y) / body weight` | 1.0 |
| `helper_side` | `-|horizontal F| / body weight` | 0.5 |
| `helper_torque` | `-|torque| / max_upright_torque` of level 1 | 0.25 |
| `foot_slide` | minus the sum over the feet of the slide of this step as P07 §5.5 defines it, over `dt`, in m/s, at most 2 per foot | 0.5 |
| `foot_scrape` | `-1` for each foot that touches the ground while the clip's foot moves faster than 1 m/s horizontally | 0.25 |
| `action_rate` | `-Σ (a_t - a_{t-1})²` | 0.01 |
| `fall` | `-1` in the step that is `Terminated`, else 0 | 50 |

- The feet's height is left out of `end_effectors`, and `foot_slide` and `foot_scrape` are there,
  because of §3.1 **(shown)**.
- `helper_side` and `helper_torque` keep the policy from swapping lift for pull; R3 limits only the
  lift.
- The definition of the slide has one home: `motion-metrics` offers the slide of one step to the task,
  so that training and measuring cannot differ.
- **Tuning.** The build may set weights, σ and the numbers of §5.2 and §5.6 from its own probes on the
  training episodes, never on the scenes of §5.8, and says in the PR what it changed and why. Once
  the full run has started, nothing changes for R3 (`CLAUDE.md`, hard rule 8).

### 5.6 Settings and levels

`[env.args.settings]` of `configs/imitation.toml`. Every key is required and an unknown one is refused
by name.

| Key | Value |
|---|---|
| `body`, `body_sha256` | `"bodies/human.body.ron"` and its hash |
| `data`, `clip`, `clip_sha256` | `"data"`, `"clips/walk.clip.json"` and the hash that `data/LICENSES.md` has |
| `episode_seconds` | 20 |
| `ground_size` | 48 (m) |
| `friction` | `[0.6, 1.0]` |
| `mass_scale`, `motor_scale` | `[0.9, 1.1]` |
| `delay_steps` | `[0, 1]` |
| `shove_interval` | `[3.0, 8.0]` (s) |
| `[lost]` | `distance` 1.0, `below` 0.30, `angle` 1.0 |
| `[helper]` | the keys of a scene's helper: the best setting of R1, with the fixed springs of P08 §5.6 |
| `[reward]` | per term its `weight`, and its `sigma` where it has one |
| `[[levels]]` | below |

- **The hashes** answer what P09 left open: a body or clip that was edited after the run is refused in
  training, on resume and in the evaluation, with both hashes in the message **(call)**. The body's
  is taken with LF line ends.
- The randomisation is narrower than P09's, since R3 is measured on the plain body with friction 0.8,
  and no wider than P09's is allowed **(call)**.
- **The helper starts at the best P08 setting** (MP-10.1): a test compares `[helper]` with the best
  setting that follows from `docs/results/r1.json` by P08's own rule.

**The levels (call),** 12 in all:

| Level | Ground height, m | Shoves, m/s | Helper factor |
|---|---|---|---|
| 1 | 0 | none | 1 |
| 2 | 0 to 0.025 | none | 1 |
| 3 | 0.02 to 0.05 | none | 1 |
| 4 | 0.02 to 0.05 | 0.3 to 0.8 | 1 |
| 5 | 0.02 to 0.05 | 0.3 to 1.5 | 1 |
| 6 to 12 | 0.02 to 0.05 | 0.3 to 1.5 | 0.8, 0.6, 0.45, 0.3, 0.2, 0.1, 0 |

A list is refused unless it is not empty, no level has a height above 0.05 m or shoves outside P09's
limits, and along the list the highest ground and the fastest shove never fall and the factor never
rises, starting at 1. So the order of MP-10.2 (flat, bumps, shoves) cannot be broken by a config.

From factor 0.45 on, the helper can lift at most 203 N, 29.5 % of the plain body's weight, so R3's
limit on the helper share is met by any policy that stays up there.

### 5.7 The curriculum in the trainer (MP-10.2)

The trainer gets an optional table; a config without it trains as before, with the same files.

```toml
[curriculum]
levels = 12
success = 0.9
```

- **Success of a segment** is the share of `timed_out` among all episodes that ended in it. Episodes
  that the checkpoint cuts off do not count. Short, failed episodes are counted more often than long
  ones, so the number errs on the hard side **(call)**.
- **A level is passed** when the success is at least `success` and at least `num_envs` episodes ended.
  Then the next segment plays the next level. The level never falls, and on the last one it stays.
- **Building the environments.** The trainer calls the factory with the two extra arguments `level`
  (from 1) and `levels`, and builds them anew only when the level changes. `make_task` puts both into
  the config text; the task refuses a `levels` that is not the length of its list. The new
  environment must have the same layout, reward terms and physics settings.
- **What is kept.** Each checkpoint folder gets `curriculum.json`: `level`, `success`, `episodes`,
  `passed`. Each line of `log.jsonl` gets `level`. A resumed run takes its next level from the newest
  checkpoint alone, so on the CPU it still equals the uninterrupted run bit for bit (MP-06.4), also
  across a change of level.
- The trainer knows nothing of ground, shoves or helpers; P12 can use the table for its own levels.

**The training config** starts from mjlab's tracking settings: 1024 environments, 24 steps, networks
256-256-128 ELU, learning rate 1e-3 with `desired_kl` 0.01, entropy 0.005, clip 0.2, 5 epochs, 4
minibatches, γ 0.99, λ 0.95. The first layer is half as wide as mjlab's (512) because the networks
learn on the CPU **(call)**. `checkpoint_every` is 200 (four episode lengths, as in P09), so a run needs at least 2400
iterations to pass every level. `iterations` comes from the speed of the smoke run and aims at one
night, about 10 hours; `--resume … --iterations` goes on from there.

### 5.8 `motion eval imitation` (MP-10.3)

```text
motion eval imitation --run runs/imitation [--checkpoint <iteration>] [--r1 docs/results/r1.json]
                      [--threads N] [--record <folder>] --out docs/results/r3.json
```

`motion eval` gets one subcommand per task, since the options differ; `motion eval standing …` keeps
its exact form. Reading a run folder becomes generic over the task's settings.

1. **The checkpoint** is the newest one whose level was passed (`curriculum.json`), so the policy is
   judged with the help it has been shown to manage. If none was passed, it is the newest, with a
   warning. `--checkpoint` names another; the file then says so in `checkpoint_rule` **(call)**.
2. **The controllers.** `policy` plays the checkpoint with the helper of its level. `r1_best` is P08's
   doll at the best setting, found in `--r1` by P08's rule, played by `motion_drive::episode::run`.
3. **The scenes.** The policy plays the ten fixed scenes of P08 (`scenes/`), unchanged but for the
   helper. Both controllers play 40 generated scenes: `walk-shoves-1` with a ground seed and a shove
   schedule of its own, drawn from the ranges of MP-09.1 for the plain body. Their number and seeds
   are constants in the code and no options, and they are not changed after the first full run.
4. The body is the plain one, without delay, and an episode ends only by a fall, a broken state or its
   length, never as "lost" (§5.2), as in P08.
5. **The same code plays both.** The environment has, besides `reset(seed)`, a reset to a given stage;
   steps, observation and correction are those of training.
6. `--record` writes the policy's episodes of the ten fixed scenes, under the names of the scenes, for
   P11. P08's come from `motion sweep --recordings`.
7. Everything is checked before the first step, an existing file is not overwritten, and the values do
   not depend on `--threads`.

**The values,** with `question: R3`. Everything P07 computes, `helper_side_share` included, for each
of these groups, with the conditions `controller` and `scenes`:

| `scenes` | Episodes | Used for R3 |
|---|---|---|
| `bumps` | `walk-bumps-1` to `-5` | `helper_share`, at most half of `best_helper_share` in the R1 file |
| `walks` | the nine walks: flat, bumps, shoves | `joint_error` below 5 cm, `foot_sliding` below 20 mm |
| `shoves` | `walk-shoves-1` to `-3` | `falls` is 0 |
| `generated-shoves` | the 40, for both controllers | `falls_per_minute` at most 0.1 |
| each fixed scene by its name | one | for reading |

Besides them `r1_best_helper_share` (`%`, copied by the command from the R1 file), `level`,
`helper_factor`, `level_passed` (0 or 1), and P09's training values. The file holds numbers only; P11
states the verdicts and asks Jann for the fifth measure.

**`walk-punch`** is played by a policy that never saw a punch, and is reported under its own name only
**(shown)**.

### 5.9 Training and smoke runs

- **CI** has no clips (G8) and the AC asks for no rising return there. A pytest trains two short
  segments with a synthetic cyclic walk through `make_task` and a curriculum that is always passed,
  and finds the level risen, the checkpoint and its `curriculum.json` **(call)**.
- **The build session** trains on the real clip with `configs/imitation.toml` and fewer iterations for
  at most 15 minutes, on Windows, and reports in the PR: return, episode length, level, steps per
  second, and `motion eval imitation` on the result as a check of the command, not as R3.
- **"Runs for Jann"** then gets the two commands, the expected time and the run folder.
- R2 should be run first. If PPO does not even learn to stand, a night of imitation will hardly do
  better, and the reason should be found first.

## 6. Contracts

**Used, as written:** `body`, `clip`, `scene` (version 2), `layout`, `episode`, `results`.
**Changes needed:** none. The checkpoint folder is P06's and no contract; `curriculum.json` is added to
it, and `motion-policy` does not read it.

## 7. How each criterion is proven

CI has no clips, so tests use a synthetic cyclic walk and say so. Tests with the real clip are marked
`#[ignore = "needs data"]` and run in the build session.

| AC | Tests |
|---|---|
| MP-10.1 | `conformance::check` on the task. Each reward term on a hand-made state with a known answer: 1 at the clip's own state for the tracking terms, 0 without helper for the costs, feet moved up only change nothing in `end_effectors`; the slide equals that of P07 on the same steps. A correction of 0 gives P08's episode bit for bit; a correction moves the target by itself and not past a limit. The config's helper is the best setting of `docs/results/r1.json`. Observation: each term on a known state; turning and moving doll and clip together changes nothing. Each of the three "lost" limits just inside and just outside. A wrong hash is refused, with both named |
| MP-10.2 | Levels: the scene of each level has its ground, shoves and helper limits; every rule of §5.6 for a bad list. Trainer, on a stand-in environment whose success is set by the test: rises at the limit and not just below it, not with too few episodes, one level at a time, stays on the last; a run cut and resumed across a change of level equals the whole one bit for bit; a run without the table writes the files it wrote before. The pytest of §5.9 |
| MP-10.3 | `motion train imitation` starts its config. `motion eval imitation` on a small run folder of a synthetic policy, with a synthetic clip, writes a file that `results::load` accepts with every group of §5.8; picks the newest passed checkpoint; one and four threads give equal values; the generated scenes are the same every time, are valid and differ from each other; `--record` writes ten episodes that `motion measure` measures to the same numbers; `motion eval standing` still works as before |

## 8. Interfaces for other phases

| Phase | Uses |
|---|---|
| P11 | `docs/results/r3.json` with the groups of §5.8, the recordings of `--record`, the fixed limits of R3 |
| P12 | the module as a pattern: correction on the clip, `reference`, reward weights as a map; the trainer's `[curriculum]`; the subcommands of `motion eval` |

## 9. Risks

| Risk | Handling |
|---|---|
| Sliding below 20 mm and joint error below 5 cm pull against each other, since the clip itself slides | §5.5 gives the feet room and rewards both. If it is not enough, R3 says so; neither limit moves |
| The sliding measure counts scraping and shuffling under a shove | It is P07's definition and stays; `foot_scrape` trains against it |
| The run sticks at an early level | The log shows level and success. The result is then the last passed level, which is an answer too |
| One night of training is too little | `--resume` goes on; the PR names the speed. A GPU helps only the learning part |
| Levels every 200 iterations waste time on easy ones | The first levels cost at most 5 segments; the segment is as short as P06's advice on episode lengths allows |
| Building a bumpy ground at every reset is slow when episodes are short | 48 m instead of 80 m: 37,000 cells instead of 102,000; the smoke run measures it |
| The policy follows the clip by leaning on the sideways force, which R3 does not limit | Its cost in the reward, its factor in the levels, and `helper_side_share` in the file |
| At factor 0 nothing pulls the doll to its path | The policy sees its offset and is rewarded for it |
| The generated scenes come from the ranges the policy trained on | Wanted: R3 names these ranges. The ground and shoves themselves are new |

## 10. Review Focus

The inputs most likely to break this phase:

- Off-by-one between clip and state: targets and `clip_joint_*` at the end of the coming step, reward
  and offsets at the end of the last one, the helper at its start; the wrap of the cyclic clip, and
  `from` near its end.
- The correction: at a limit, with a clip angle beyond it, with a delay, right after `reset`.
- Rotation errors with quaternions of opposite sign and near 180°; frames of the offsets with a turned
  pelvis.
- `reset(seed)` alone decides the episode for a given level; the order of the draws; a height of
  exactly 0; levels without shoves; factor 0.
- The level across checkpoint, resume and `--iterations`; a crash between checkpoints; no finished
  episode in a segment; the environments closed when they are rebuilt.
- The slide of a step without a previous step, and with several contacts per foot.
- `motion eval`: training's "lost" and randomisation must not leak into it; the choice of the
  checkpoint; equal scenes for both controllers; no option that lets someone pick lucky seeds.
- Paths with spaces and `\`; CRLF in the body file's hash; a missing `data/`.

## 11. Left to the plan

The order of the tasks, exact Rust and Python names, how the shared parts leave `standing`, the texts
of errors, the synthetic walk and policy of the tests, and the number of iterations of the full run.
