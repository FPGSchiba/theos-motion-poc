# P12 · Strike toward a target — phase spec

Status: accepted when Jann merges this file · 27 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P12; result question R4, §4
Decision: `docs/decisions/0018-strikes-from-a-held-guard.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming. **(shown)** is a proposal he was shown
there and did not object to. **(call)** is a choice of this spec that he has not seen; correct it in
the review.

## 1. Goal

The human doll walks with its fists in guard. It is told a point and a time, 110 to 600 ms ahead. It
learns, with PPO inside Rapier, to bring its right fist to that point at that time, near its top
speed, without falling. Two commands give Jann the full run and the numbers of R4: can a learned
strike be timed?

**Not in this phase:** an object at the target or an impact, a punch out of swinging arms, other
punches or the left hand, a choice between punches, bumps and shoves, a moving target, and any change
to a clip, to a motor or to a limit of R4.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-12 Strike**
- MP-12.1 A task whose inputs include the target position and the seconds until the strike is due,
  varied 110–600 ms, with reward for fist position and speed near the due time only.
- MP-12.2 `motion train strike` and `motion eval strike` write the measures of R4.

R4, from the umbrella's §4: 99 of 100 strikes within 0.2 m of the target (DeepMimic reached 99 % at
0.2 m with a task reward); speed peak within ±17 ms of the due time in 90 of 100; standard deviation of
peak fist speed 3–12 %. Nothing here changes these limits.

## 3. State of the art

Checked on 27 Dec 2026. "Summary" means that the tool gave a summary of that part, not its text.

| Part | What exists | Rebuilding? Still the state of the art? | Choice |
|---|---|---|---|
| Hitting a point at a time | [HITTER](https://arxiv.org/html/2508.21043v2) (table tennis, 2025): PPO; inputs are the target of the racket relative to the base, its velocity and the time to strike; a swing clip whose strike lies at a fixed frame; dense imitation rewards, and goal rewards with high weights only in a short window around the hit; several swings per episode of 10 s | Runs in another simulator (G2). The recipe is current | Copied (§5), in our own task |
| Rewarding the hit | [Learning Human-Like Badminton Skills](https://arxiv.org/html/2602.08370) (2026): in its last stage the reward is an indicator, 1 while the time to the hit is below a small ε, times `exp(-error²/σ)`; the time to the hit is an input. ε and the weights are not given. HITTER does the same | Confirms MP-12.1's "near the due time only" | A window of ±1 step (§5.5) |
| Strike task of R4's source | [DeepMimic](https://arxiv.org/abs/1804.02717) (2018, summary): reward `exp(-4·d²)` until the target is hit, 0.7 imitation and 0.3 task; hit within 0.2 m; 99 % with the task reward, 19 % with imitation only. It has no due time | Older; its number is R4's limit | Its hit rule is reported beside ours (§5.8) |
| Boxing | [HoloBoxing](https://arxiv.org/html/2610.32909) (2026): a small planner over a frozen, pretrained whole-body controller | Needs a controller trained on many motions; ours knows one walk | Not used (§4.3) |
| Tracking recipe | P10's sources. [whole_body_tracking](https://github.com/HybridRobotics/whole_body_tracking) was archived on 16 Oct 2026 and names [mjlab](https://github.com/mujocolab/mjlab) as successor | Unchanged since P10 | P10's terms and weights |
| Clip, guard, laying it over the walk | `motion-clips`, `motion_drive::Track` (P03, P08) | Exist, but cannot hold a pose | One optional key in the scene (§6) |
| PPO, curriculum, bridge, playing a policy | P06, P10, P05, `motion-policy` | Exist | Used as they are |
| Finding the peak | `motion_metrics` strike reports with attempts (P07) | Exists | Used |

No new crate or Python package is needed, so nothing had to be probed on the toolchain. In
`motion-tasks` and `motion-metrics` we write only what is bound to our doll: the schedule of strikes,
three observation terms, two reward terms and the two measures of aim and timing.

### 3.1 What the probes showed

A throwaway program outside the repository, on Windows, with the real clips, on the merged code of
P10. **These numbers chose the design. They are not results of R4.**

- **The clip.** `cross_right` lasts 2.43 s. Laid over the walk, the fist reaches the guard after 250
  ms, stays there nearly still until 533 ms, and peaks at 617 ms with 6.9 to 7.0 m/s. So the punch
  itself takes 84 ms, 5 steps. It is back in guard about 0.8 s after the peak. This is the same for
  100 starts over the walk.
- **The peak is not the end of the reach.** At the peak the fist is 0.47 m in front of the pelvis,
  0.24 m to the right and 1.26 to 1.32 m high; it goes on to 0.86 m in front, at 2 to 4 m/s. So a
  target at the point of the peak is struck through.
- **The doll without learning is late and beside the point.** With P08's helper at the best setting of
  R1, and at the stiffer one of P08 §5.7, all 100 punches peak 1 or 2 steps late, most of them 2. At
  the due time the fist is 32 cm and 21 cm (medians) from the clip's own point. Both timing and aim
  have to be learned, even for a target that never moves.
- **The corrections reach the targets.** From the clip's pose at the peak, corrections of up to 0.5
  rad on spine, shoulder, elbow and wrist bring the fist to all 27 points of a grid over the box of
  §5.4 (corners, edges, middles): within 5 cm for 25, 6 cm and 15 cm for the two others (high, far
  right). With 0.3 rad one point stays 23 cm away. This is geometry of a pose, not a punch.
- **P10 learned the help away quickly:** its log reaches a helper of 20 % after 2800 of 19,200
  iterations, on bumps and under shoves. Its run then stuck at 10 %.

## 4. Architecture

Chosen by Jann on 27 Dec 2026 **(Jann)**.

### 4.1 What the doll does before it is told

| Option | Trade-off |
|---|---|
| **A. It walks with its fists in guard (chosen)** | All of 110 to 600 ms is possible, since the punch from the guard takes 84 ms. R4 says how well a ready fighter times a strike |
| B. It walks with swinging arms | More general; below about 330 ms the clip cannot be followed, so short times would measure the clip |

### 4.2 Where the timing of the punch lives

| Option | Trade-off |
|---|---|
| **A. A key `hold` on a scene's clip: held at a time until a step (chosen)** | Recordings, metrics and viewer know what the doll should do. Scene version 3, a contract change (§6) |
| B. Two copies of the clip blended over each other | No contract change; the blend starts 20 steps before the hit, and the shortest notice is 7, so the policy could see the strike before it is told |
| C. Only inside the task | Nothing else changes; a recording no longer holds its reference |

### 4.3 What is trained

| Option | Trade-off |
|---|---|
| **A. One new policy for the whole body (chosen)** | P10's action, curriculum and trainer as they are; it learns to walk again |
| B. Go on from P10's policy | Less training; the trainer needs code to widen a network and its normaliser |
| C. P10's policy frozen, a small one on top | Least training; P10's legs never felt a punch and fell on `walk-punch` |

### 4.4 What "within 0.2 m of the target" means

| Option | Trade-off |
|---|---|
| **A. The fist's distance at the due time (chosen)** | Aim and timing together; stricter |
| B. The closest the fist gets during the strike | Nearer to DeepMimic; an early or late hit counts. Reported beside A, not used for R4 |

```text
seed ─> schedule: due step, notice, target ──┬─> scene: walk + punch, held in guard until due - 4
                                             └─> observation, from the notice on: target, seconds
step: Driver ─> targets + correction (delayed) ─> World ─> P10's rewards + strike, only due ± 1

motion eval strike: newest passed checkpoint ─┐
                    P08's doll, no learning ──┴─> the same 100 strikes ─> r4.json
```

## 5. Design

### 5.1 Code

```text
crates/motion-tasks/src/
  tracking/        what imitation and strike share, moved out of `imitation` without a change of
                   behaviour: correction, reference, lost, the tracking observation, the reward table
  strike.rs        the environment: reset, step, reset to a given strike
  strike/
    settings.rs    the settings of §5.6
    schedule.rs    the strikes of an episode (§5.2)
    episode.rs     seed + level -> body, scene, stage, world
    layout.rs      the layout `strike` (§5.3)
    reward.rs      the two terms of the strike; the others come from `tracking`
    generated.rs   the 100 strikes of R4 (§5.8)
crates/motion-metrics/src/aim.rs    distance and timing of a strike against its target (§5.8)
```

- One line each in `crates/motion-bridge/src/tasks.rs`, `motion train` and `motion eval` (decision
  0015).
- The names of the modules are the plan's. **What must hold:** P10's tests stay as they are and pass,
  and `motion eval imitation` on the same run folder gives the values of `docs/results/r3.json`
  bit for bit before and after.
- The play loops of `eval/standing` and `eval/imitation` are alike; with this third task they become
  one, as P10's rulings asked.

### 5.2 The strikes of an episode

Times are whole steps. A strike has a **due step** `d`: it is due at the end of step `d`, the time
`(d+1)·dt`, where a strike report puts a peak. It has a **notice** of `k` steps: the policy is told in
the observation before step `d + 1 - k`, which then says `k·dt` seconds.

- **`k` is drawn evenly from 7 to 36**, all whole steps between 110 and 600 ms (117 to 600 ms).
- **The reference.** The punch clip is laid over the walk from its frame 32, the end of the guard:
  `from` and the time of its hold (§6) are both 32/60 s. So the walk blends straight into the guard,
  which stands still until step `d - 4`. The clip then plays on, and its frame 37, the peak, falls
  on the end of step `d`. The way of the fists into the guard at the clip's start is not used. A
  test finds that peak with the detector in the clip itself, so that a changed clip cannot shift it
  unnoticed.
- **No strike can be seen early.** The guard is a still pose, and the fist of the reference starts
  to move at step `d - 4`, at least 2 steps after the notice. (The central difference of the track
  gives a first velocity at the very end of the hold, one observation earlier; that is still after
  the notice.) The next punch is laid over the last one a fixed 48 steps (0.8 s) after its due step,
  whenever it is due itself. A test compares two episodes that differ only in the due step: their
  observations are equal in bits up to the first notice.
- **Training.** The first notice comes at a step drawn evenly from 75 to 150, each later one 75 to
  150 steps after the due step before it. By then the guard has its full weight: the blends end
  after 15 steps and 63 steps. Strikes are drawn as long as the due step lies at least 30 steps
  before the end of the episode; after the last one the guard is held to the end, unless its layer
  would start after the end **(call)**. An episode of 20 s has about 8 strikes.

### 5.3 Observation and action: layout `strike`, version 1

The 183 numbers of layout `imitation`, in the same order and with the same meaning (P10 spec, §5.3),
then:

| Observation term | Size | Unit | What |
|---|---|---|---|
| `strike_told` | 1 | 1 | 1 from the notice until the observation before step `d + 1`, else 0 |
| `strike_seconds` | 1 | s | the time until the strike is due, `(d + 1 - n)·dt` before step `n`; 0 while not told |
| `strike_target` | 3 | m | the target minus the doll's pelvis, in the doll's pelvis frame; 0 while not told |

188 numbers. The last observation with a target is the one before step `d + 1`, the last rewarded
step, with 0 seconds. The action is P10's: corrections of ±0.5 rad to the clip's angles of all 32
axes, with its rules for limits and delay (P10 spec, §5.3). A policy that always gives 0, with the
plain body and full helper, gives P08's doll on the same scene bit for bit.

### 5.4 The target

- A target is a fixed point in the world: where the clip's right fist is at the due time, plus an
  offset drawn evenly from a box: **±0.30 m sideways, ±0.25 m in height, ±0.15 m along the walk
  (shown)**.
- The box is much larger than R4's 0.2 m on purpose: even a fist that always came exactly to the
  middle would be within 0.2 m of only 34 % of the targets, the share of the box in that ball. So R4
  cannot be passed without aiming.
- Nothing is there to be touched. The fist passes through.

### 5.5 Reward

**P10's 14 terms with the weights and σ of `configs/imitation.toml`,** against the reference with the
punch; the feet and the legs are those of the walk. Besides them:

| Term | Value, only in the steps `d - 1`, `d`, `d + 1`; else 0 | σ | Weight |
|---|---|---|---|
| `strike_position` | `exp(-e²/σ²)`, `e` the distance of the fist's centre to the target | 0.2 m | 20 |
| `strike_speed` | `exp(-e²/σ²)`, `e` the fist's speed relative to the pelvis minus that of the clip at its peak | 1.5 m/s | 10 |

- The window is the ±17 ms of R4. Outside it these terms are 0, as MP-12.1 asks; an earlier or later
  strike is held back only by the terms that follow the clip.
- The weights are per step, as all others. Following the clip gives about 5 per step, so the 3 steps
  of a strike are worth about 18 steps of walking, more than the fist loses while it leaves the
  clip's path toward the target **(call)**.
- **Tuning.** As in P10: the build may set weights, σ and the numbers of §5.2 and §5.6 from its own
  probes on training episodes, never on the strikes of §5.8, by a rule written down before the probe,
  and says so in the PR. The range of the notice, the box of §5.4 and the window are not tuned. Once
  the full run has started, nothing changes for R4 (`CLAUDE.md`, hard rule 8).

### 5.6 Settings and levels

`[env.args.settings]` of `configs/strike.toml`, all keys required and unknown ones refused. The keys
of the imitation task keep their names, meaning and values, but for:

| Key | Value |
|---|---|
| `punch`, `punch_sha256` | `"clips/cross_right.clip.json"` and the hash that `data/LICENSES.md` has |
| `[strike]` | `part` `"right_hand"`, `hold_frame` 32, `peak_frame` 37 (in 1/60 s of the clip), `notice_steps` `[7, 36]`, `pause_steps` `[75, 150]`, `box` `[0.30, 0.25, 0.15]` |
| `shove_interval` | does not exist |
| `[[levels]]` | `helper_factor` only |

- `notice_steps` must be a part of 7 to 36, and `box` at most that of §5.4 **(call)**.
- **Ground:** flat, no shoves **(shown)**. Friction, masses, motor strength and delay vary as in P10.
- **Levels (call),** 4 in all: a helper factor of 1, 0.6, 0.3, 0.2. The full helper is the best
  setting of R1, as in P10.
- **Why the ladder ends at 0.2 and not at 0.** A level is passed by not falling; the trainer does not
  see how well the doll strikes. R4 plays the newest passed checkpoint, so a run that sticks at a
  level it cannot pass would be judged by an old checkpoint, as P10's was at iteration 7400 of
  19,200. 0.2 is what P10 managed under harder conditions. On the last level every passed segment
  gives a newer checkpoint. R4 asks about timing, not about the helper; its share is reported.

**The training config** is that of `configs/imitation.toml`, with `levels` 4 and `success` 0.9 under
`[curriculum]`. `iterations` comes from the speed of the smoke run and aims at one night, about 10
hours.

### 5.7 An episode in training

As in P10 (P10 spec, §5.2) with these differences: the ground is always flat, there are no shoves, and
the draws are, in this order: the body, the delay, the time in the walk, then for each strike the
pause, the notice and the three numbers of the target. It ends by a fall, a broken state, "lost" or
its length of 20 s. A missed strike does not end it.

### 5.8 `motion eval strike` (MP-12.2)

```text
motion eval strike --run runs/strike [--checkpoint <iteration>] [--r1 docs/results/r1.json]
                   [--threads N] [--record <folder>] --out docs/results/r4.json
```

1. **The checkpoint** is chosen by P10's rule: the newest whose level was passed; if none was, the
   newest, with a warning; `--checkpoint` names another and the file says so.
2. **The 100 strikes** are 100 episodes with one strike each, `strike-001` to `strike-100`: the plain
   body, flat ground with friction 0.8, no delay, the time in the walk, a notice at step 75 to 150,
   `k` and the target drawn as in training. Number and seed are constants in the code and no options,
   and they do not change after the first full run. An episode ends 30 steps after its due step, by a
   fall or by a broken state, never as "lost".
3. **Two controllers play the same 100:** `policy` with the helper of its level, and `no_learning`,
   P08's doll at the best setting of R1, played by `motion_drive::episode::run` **(shown)**.
4. **One attempt per strike:** from the step of the notice, `d + 1 - k`, to `d + 15`. The strike
   report gives the peak by its contract. The policy's reports are not written as files.
5. Everything is checked before the first step, an existing file is not overwritten, and the values
   do not depend on `--threads`. `--record` writes the policy's 100 episodes; their `conditions` hold
   `strike_due_step`, `strike_notice_step`, `strike_target_x`, `_y` and `_z`, and the body, the scene
   and its hold are in the header as always.

**The values,** with `question: R4`, each with the condition `controller`:

| Value | Unit | What | R4 |
|---|---|---|---|
| `strikes_on_target` | count | the fist's centre is at most 0.2 m from the target at the end of step `d` | at least 99 |
| `strikes_on_time` | count | the peak is in step `d - 1`, `d` or `d + 1` | at least 90 |
| `peak_limb_speed_spread` | % | P07's, over the peaks of all strikes found | 3 to 12 |
| `target_distance` | cm | the mean distance at the end of step `d`, over the strikes that got there | |
| `strikes_past_target` | count | the closest distance in the attempt is at most 0.2 m, DeepMimic's rule | |
| `peak_delay`, `peak_delay_spread` | ms | mean and standard deviation of the peak's time minus the due time | |
| everything P07 computes over the 100 episodes | | `falls`, `helper_share`, `peak_limb_speed`, `missed_attempts`, … | |

- A doll that falls or breaks before the end of step `d` misses the target, and its strike is not on
  time, whatever its fist did **(shown)**. Its peak, if the detector finds one, counts in the spread,
  as in P07.
- `strikes_on_target`, `strikes_on_time`, and a count `strikes_due` come also for three bands of the
  notice, with the condition `notice`: `7-12`, `13-24` and `25-36` steps **(call)**. R4 has no limit
  for them; they say how short a warning is enough.
- Also P10's values about the run: `level`, `helper_factor`, `level_passed` and the training values.
- The file holds numbers only. The verdict is `motion compare`'s (§8).

### 5.9 Training and smoke runs

- **CI** has no clips (G8). A pytest trains two short segments through `make_task` with a synthetic
  walk and punch and a curriculum that is always passed; it finds the checkpoints and the level risen.
- **The build session** trains `configs/strike.toml` on the real clips with fewer iterations for at
  most 15 minutes on Windows. The PR reports return, episode length, level, the two strike terms and
  steps per second, and `motion eval strike` on the result as a check of the command, not as R4.
- **"Runs for Jann"** then gets the two commands, the expected time and the run folder.

## 6. The contract change

Scene format, **version 3**, in a PR of its own that waits for Jann (`CLAUDE.md`, "Parallel
sessions", 4). Page, code, example, tests and the example episode change together. The ten fixed
scenes stay as they are, at version 2.

A clip of `clips` gets one optional key:

| Key | Content |
|---|---|
| `hold?` | the clip stands still at a time of its own until a step: `(at: 0.5333, until_step: 120)` |
| `at` | the time in the clip at which it is held, in s, at least `from` |
| `until_step` | the step from which it plays on, at least `start_step`; it may lie beyond the scene |

- The clip plays from `from` to `at`, keeps that pose with all velocities 0 until the start of
  `until_step`, and then plays on from `at`. Within 1 ms of either end of the hold the velocity is
  the track's usual central difference. When it reaches `at` only after `until_step`, it is not
  held.
- The blends count in episode time, so a clip can blend in while it is held. Its 0.5 s to play (P08)
  include the hold.
- Only a later clip may have `hold`; on the base it is refused, since the walk would stop **(call)**.
  `at` beyond the clip's end is an error when the clips are loaded.
- **Scenes of version 2 are still read (call); Jann has not seen this.** He chose the hold knowing that
  old episodes would become unreadable. That would do more harm than he was told: every run of
  `motion compare` reads the recordings of P08 and P10 again and checks them against the hashes in
  Jann's `look.json` (P11 spec, §5.3, §5.7), so R4 could never be added to P11's report. `hold` is
  optional, so a scene of version 2 means the same in version 3 with nothing to convert. The reader
  therefore accepts both versions, alone and inside an episode; what is written is version 3.
  `docs/contracts/README.md` gets this as the second exception to "one version per format", after
  results. A scene of version 1 stays refused.
- **The episode format stays at version 1.** A test reads an episode with a scene of version 2.
- **The alternative,** if Jann does not want the exception: this PR merges only after P11's answer is on
  `main`, as first agreed with P11, and `motion compare` needs a way to add R4 without the recordings.

The phase branch can be built on the contract's branch; its own PR opens after the contract PR is
merged, so that it touches no protected path.

**Other contracts,** used as written: `body`, `clip`, `layout`, `episode`, `strikes`, `results`.

## 7. How each criterion is proven

CI has no clips, so the tests make a synthetic cyclic walk and a synthetic punch and say so. Tests
with the real clips are marked `#[ignore = "needs data"]` and run in the build session.

| AC | Tests |
|---|---|
| MP-12.1 | `conformance::check` on the task at every level. The observation: the three terms on a known state, before, at and after the notice and after the due step; turning and moving the doll, the clip and the target together changes nothing; episodes that differ only in the due step are equal in bits up to the notice; over many seeds every `k` from 7 to 36 occurs and none else, and the targets fill the box and do not leave it. The reward: both terms have their known value in the steps `d - 1`, `d`, `d + 1` and are exactly 0 in `d - 2`, `d + 2` and without a strike, on the target or not. A correction of 0 gives P08's episode in bits on a scene with holds. The peak of the reference falls on the due step. The pytest of §5.9 |
| MP-12.2 | `motion train strike` starts its config. `motion eval strike` on a small run folder of a synthetic policy writes a file that `results::load` accepts, with every value of §5.8 for both controllers; the 100 strikes are the same every time and differ from each other; one and four threads give equal values; recorded episodes give the same distances and peaks again. `aim`, on synthetic episodes with a known answer: 0.2 m exactly and just above; a peak 1 and 2 steps off on both sides; a fall just before, in and after step `d`; no strike found; a broken episode |

For the contract (`motion_drive::track`, no AC of its own): the pose before, in and after a hold; a
hold from the first step; velocities 0 in it and those of the clip after it; a blend during a hold; a
hold past the end; every refusal of §6; a scene without `hold` gives the same poses as before, in
bits; scenes and episodes of version 2 are read, a scene of version 1 is not.

## 8. Interfaces for other phases

| Phase | Uses |
|---|---|
| P11 | `docs/results/r4.json`. The build of P12 adds R4's three measures to `measures` in `motion-compare` and the option `--r4` to `motion compare`, since P11's build is merged by then (P11 spec, §8). After Jann's full run, `motion compare` runs once more, in the `docs/` PR with `r4.json` |

**Agreements with other sessions:** with P11, on 27 Dec 2026: P11 has decision 0017 and P12 has 0018;
P12 adds R4 to `motion-compare` after P11's build is merged. P11's spec (§8) also says that the scene
change merges only after P11's answer. With both versions read (§6) this order is not needed; it holds
until Jann has approved this spec.

**P12 owns in the build:** `crates/motion-tasks`, `crates/motion-metrics/src/aim.rs`,
`crates/motion-drive/src/track*`, `crates/motion-cli/src/commands/eval*` and `train.rs`,
`crates/motion-bridge/src/tasks.rs` and `configs/strike.toml`; after P11's build, the entries of R4 in
`crates/motion-compare`; and in the contract PR `docs/contracts/`, `crates/motion-formats/src/scene*` and
`envelope.rs`.

## 9. Risks

| Risk | Handling |
|---|---|
| 99 of 100 on target at the due time is hard: a fist at 7 m/s moves 12 cm in one step, so one step late can already miss | It is Jann's choice (§4.4). `strikes_past_target` and `peak_delay` show whether aim or timing failed. The limit stays |
| The highest and farthest targets are at the end of the corrections' reach (15 cm left in §3.1) | Inside 0.2 m. If the smoke run shows that they are never reached, the PR says so; the box is not made smaller |
| The fist's speed hardly changes over 3 steps of the clip (7.0, 7.0, 6.8 m/s), so the peak can slip by a step or two | The motors were late by up to 2 steps without learning; the policy sees the time and can lead. `peak_delay` shows it |
| Peak speeds that are too equal: a spread below 3 % is outside R4 too | Reported as it is. Nothing is made uneven on purpose |
| The policy learns to walk and not to strike, since the levels only ask it not to fall | The log has both strike terms per iteration; the smoke run looks at them. Both terms are part of the return |
| The doll strikes well only with the helper's sideways pull | `helper_side_share` and `helper_factor` are in the file |
| Moving the shared parts changes the imitation task unnoticed | P10's tests in bits, and the comparison of §5.1 with `r3.json` |

## 10. Review Focus

The inputs most likely to break this phase:

- Off-by-one between notice, due step, hold and peak: the first and the last observation with a
  target, `k` = 7 and `k` = 36, the three rewarded steps, `until_step` against the end of a step.
- Something that gives the strike away before the notice: the reference, its velocities, the last
  layer after the last strike, a term of the observation that is not 0.
- Several punch layers at once: the end of one blend in the hold of the next, a punch that still plays
  when the next begins, an episode with no strike left to draw.
- The target and the pelvis frame with a turned pelvis; the target against the track, not the doll.
- `aim`: a fall in step `d` itself, a peak outside the attempt, a doll without a peak, counts that
  must be out of 100 and not out of the strikes found.
- `motion eval`: training's "lost", delay and randomisation must not leak into it; both controllers on
  equal strikes; no option that lets someone pick lucky seeds.
- A `hold` in a scene whose clip has another rate or length; `at` equal to `from`, to the clip's end.
- The moved parts of P10: order of the reward terms, order of the draws, bits.

## 11. Left to the plan

The order of the tasks, exact Rust names, how the shared parts leave `imitation`, the texts of errors,
the synthetic clips and policy of the tests, and the number of iterations of the full run.
