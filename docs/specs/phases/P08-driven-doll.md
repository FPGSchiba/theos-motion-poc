# P08 · Driven doll — phase spec

Status: accepted when Jann merges this file · 25 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P08; result question R1, §4
Decision: `docs/decisions/0013-driving-the-doll.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming. **(shown)** is a proposal he was shown
there and did not object to. **(call)** is a choice of this spec that he has not seen; correct it in
the review.

## 1. Goal

The doll follows a clip with its motors while a limited helper holds it up, takes shoves, and throws
a punch out of a walk. One command runs this over a grid of helper settings and writes the numbers of
R1: how far a body gets without learning. P10 starts from this code and from its best setting.

**Not in this phase:** learning, rewards and randomisation (P09, P10), tuning the motors of the body
file, feet that adapt to the ground, turning walks, the comparison report (P11).

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-08 Driven doll**
- MP-08.1 Motors track the clip's target angles and target velocities.
- MP-08.2 A helper on the pelvis has three separate limits: upward force, sideways force and upright
  torque; each is a setting of the scene.
- MP-08.3 Shoves follow the scene's schedule as force for a time on a named part.
- MP-08.4 `motion sweep` runs a grid of hip target, helper spring and the three limits over the
  fixed scenes and writes the measures of R1 to a results file.
- MP-08.5 A punch can start at any step of a walk; 100 such starts give strike reports.

The limits of R1 are in the umbrella, §4. Nothing here changes them.

## 3. State of the art

Checked on 25 Dec 2026.

| Part | What exists | Finding | Choice |
|---|---|---|---|
| Motor targets | [DReCon](https://theorangeduck.com/media/uploads/other_stuff/DReCon.pdf) §6.1, §6.4 (2019); [Unreal Physics Control](https://dev.epicgames.com/documentation/unreal-engine/API/Plugins/PhysicsControl/FPhysicsControlData) | DReCon sets the clip's joint angles as targets of PD motors and calls them usually unstable without its policy. Unreal has a multiplier for the animation's velocity in its targets, as MP-08.1 asks | Rapier's motors with angle and velocity, as P02 built them |
| Helper | [Residual Force Control](https://arxiv.org/abs/2006.07364) (2020); [Skeleton2Humanoid](https://arxiv.org/pdf/2210.04294) (2022) | Both let a policy choose the outside forces; the first punishes them in the reward, the second lowers their scale during training. No newer method was found in our search. A fixed spring with limits is simpler and can be swept | Own code, one small module |
| Laying a punch over a walk | Animation blending in game engines; [`bevy_animation`](https://crates.io/crates/bevy_animation) 0.20 | Tied to an engine's own skeleton and clips. Ours has to use P03's sampler and the angle measure of `body.md` | Own code on `motion-clips` |
| Running the grid | [`rayon`](https://crates.io/crates/rayon) 1.12, in the workspace since P05 | One episode is one job; worlds are independent | `rayon` |
| Measures | `motion-metrics` (P07) | Has all but the sideways force | Used, plus one metric |

**Are we rebuilding something that exists?** No. **Is the plan still the state of the art?** It is
knowingly not: tracking without learning is the baseline that R3 has to beat.

### 3.1 What the probes showed

A throwaway program outside the repository, on macOS (Apple silicon), `rapier3d` 0.36.1, with the
real clips and `bodies/human.body.ron`, ground of ±5 cm. **These numbers chose the design and the
ranges of the grid. They are not results of R1.**

- **The doll walks with help.** With 500 N of lift or more it never fell in the sweep of the lift, and
  the settings that also kept pace had a helper share of 61 to 80 %. At 400 N it fell in half of the
  runs of 10 s and in all of 30 s that were tried; at 300 N it always fell.
- **An upright torque limit of 100 N·m was too little** to stay up, 200 was enough. **A sideways limit
  of 200 N** was mostly too little to keep pace, 400 was enough.
- **The share alone flatters the walk.** In these runs the feet slid 18 to 220 cm per footstep and
  the joints were 7 to 17 cm off the clip. In the punch runs the helper also pushed sideways with
  about 200 N, which the helper share does not count.
- **Upright torque and damping.** The force is computed once per step, and the pelvis alone is
  light. With a stiffness of 1000 N·m/rad a damping of 10 to 50 N·m·s/rad was calm (torque changes
  of 19 to 31 N·m per step); at 100 the torque flipped by 645 N·m from step to step. Lift and
  sideways force stayed calm at every value tried.
- **Following the pelvis's turn as well as its tilt** gave 12 cm of joint error instead of 19 cm.
- **Target velocities help:** 12.1 cm of joint error instead of 14.2 cm without them.
- **Blending a punch in within 0.1 s makes a false peak:** the arm is thrown into the guard at 11 to
  13 m/s, while the punch itself peaks at 6.9 m/s. The peak then lies in the blend in 22 to 30 of 100
  runs. With 0.25 s, and the chest laid as in §5.2, it never did.

`internal_pgs_iterations`, which P02 left to this phase:

| Iterations | Step time | Joint error, walk on bumps | Peak fist speed over the clip's |
|---|---|---|---|
| 1 (Rapier's default) | 0.14 ms | 12.1 cm | 127 % |
| 2 | 0.12 ms | 11.8 cm | 112 % |
| 4 | 0.17 ms | 14.8 cm | 103 % |
| 8 | 0.27 ms | 15.6 cm | 99 % |

More iterations make the motors follow the punch better. The walk does not get better, probably
because stiffer legs push harder against the ground; that was not examined. The step times are from
single runs. §5.7 settles the number.

## 4. Architecture

Jann chose on 25 Dec 2026.

### 4.1 Where the driving lives

| Option | Trade-off |
|---|---|
| **A. A new crate `motion-drive` (chosen, Jann)** | Clip targets, helper and shoves are three parts that fill `Controls` by a direct call. Sweep, `motion measure` and P10 share them; P10 replaces or adds to one part |
| B. Inside `motion-sim` | One crate fewer; the simulation would then depend on clips |

### 4.2 How the helper pushes

| Option | Trade-off |
|---|---|
| **A. A capped spring force, computed once per step (chosen, Jann)** | Fits `World` as it is; the recorded force is exactly the applied one; every number is a setting. Too much damping chatters (§3.1) |
| B. A spring joint in Rapier's solver | Calm at any damping; but `World` changes, its lift also pulls down, and the force has to be read back from the solver |

### 4.3 How a punch is laid over a walk

The legs keep walking in all three. Speeds from the probe, 1 to 8 internal iterations for A, 1 and 4
for B and C.

| Option | Peak speed over the clip's | Spread | Trade-off |
|---|---|---|---|
| **A. The whole upper body, the chest turned as in the punch clip (chosen, Jann)** | 99–127 % | 4–5 % | The aim does not swing with the hips |
| B. The whole upper body, relative to the hips | 90–104 % | 3–7 % | The aim swings with every step |
| C. Only the punching arm | 101–108 % | 2–4 % | Simplest; no body behind the punch |

### 4.4 The spring of the sideways force

The scene format limits the sideways force but has no spring for it. **(Jann)** It gets the keys
`side_stiffness` and `side_damping` (§6), instead of using the lift's spring for both, which would tie
the two together in the sweep.

```text
Scene, Body, clips ─> Driver ──┬─ track:  clips ─> pose of the clip at a time ─┐
                               ├─ helper: pose + state of the pelvis ──────────┼─> Controls ─> World::step
                               └─ shoves: schedule ────────────────────────────┘        │
                                                                                 episode::Step
        `motion sweep`, `motion measure` <── motion-metrics <── Episode, Reference <────┘
```

## 5. Design

`crates/motion-drive`, a library. It depends on `motion-formats`, `motion-sim`, `motion-clips`,
`motion-metrics`, `rayon`, `thiserror` and `tracing`; never on `motion-viewer`. Names may change in
the plan, behaviour may not.

| Module | Job |
|---|---|
| `clips` | loads the clips of a scene from the data folder, with their SHA-256 |
| `track` | the pose at any time: the base clip and the clips laid over it (§5.1, §5.2) |
| `helper` | the wrench on the pelvis (§5.3) |
| `shoves` | the pushes of a step (§5.4) |
| `driver` | puts the three together into `Controls`; also gives the start states |
| `episode` | runs a scene to an `Episode` and its `Reference`, and to a `Recorder` if there is one |
| `sweep` | grid, best setting, punches, values (§5.6) |

`motion-record` is a further dependency for `episode`; `glam`, `sha2`, `serde` and `ron`, all in the
workspace, are for rotations, clip hashes and the plan file. Every part is usable alone: P10 takes `track`
for its reward and adds the policy to the targets, and it changes the limits of `helper` during
training.

`World::new` warns that it applies neither shoves nor helper. The warning goes, and so does its test:
the world still ignores both, and its documentation keeps saying so, but the caller now does its
part **(call)**.

### 5.1 The walk (MP-08.1)

- The first clip is the **base**, placed by `PlacedClip::first`. Its placement turns and moves the
  whole track.
- **Motor targets** in step `n` are angle and velocity of the track at `(n+1)·dt`, as `episode.md`
  says, by `Pose::targets`.
- **Start.** With the pose `Clip` the start is `part_states` of the track at time 0, raised by
  `height` on bumpy ground.
- **Bumps (call).** The clip does not follow them: its path stays level, at its own height. In the
  probe, a hip target measured from the ground under the pelvis changed nothing.
- **Past the end** of a base that is not cyclic the motors hold its last pose at rest, and the
  reference has no pose (decision 0008).
- **A scene without clips** has targets of 0 for all motors, no reference, and as pose for the helper
  the start: the pelvis at rest above `position`, turned by `yaw` **(call)**.

### 5.2 A clip over the walk (MP-08.5)

Every later clip of the scene is laid over what the clips before it give.

- **Legs and root** always come from the base. A leg joint is one on the way from the pelvis to a part
  with the role `Foot`. **All other joints** come from the later clip.
- **The chest's aim.** For a joint of the upper body whose parent is the pelvis (the human's `spine`),
  the rotation is `inverse(B) · turn(yaw) · P · r`: `B` is the base's pelvis rotation in the world,
  `P` the later clip's own pelvis rotation and `r` its joint rotation. So the chest stands in the world
  as in the punch clip, turned only by the scene's `yaw`. All other joints take the clip's rotation as
  it is.
- **The limits of that joint (call).** A boxer stands side-on: over the walk, the chest of
  `cross_right` asks the spine for −69° to 50° about Y, where the body allows ±50°. It is outside the
  limits in 24 % of the combinations of clip time and step, all away from the hit, where it needs −9°
  to 11°. So every angle of this joint is clamped to its limits (`joint_angles`, clamp,
  `rotation_from_angles`) before the blend, for the targets **and** the reference, which must be a
  pose the body can take. In the probe the clamp left the punch as it was (105 % of the clip's speed
  and 4 % spread with 4 iterations, 103 % and 4 % without). In the guard the chest is therefore
  turned less than in the clip.
- This assumes that the base walks along the scene's `yaw`, as clips from `motion fetch-clips` do.
- **Blend.** Weight 0 to 1 over the first 0.25 s and back over the last 0.25 s of the part of the clip
  that plays, smoothed by `3w² − 2w³`; rotations by slerp along the shorter way. **(shown)** The
  time is a constant in the code, not a key of the scene. A later clip that plays for less than
  0.5 s, or is cyclic, is an error **(call)**.
- **Velocities** are the derivative of the blended rotation, not a blend of the two velocities, so
  that angle and velocity agree. A central difference over 1 ms on both sides is enough; the
  `f32` of `rotation_from_angles` adds about 1e-4 rad/s, which the tests allow for. Where one side
  has no pose, the difference is taken on the other side.
- A later clip may start at any step, 0 included. It keeps playing while the base goes on.

### 5.3 The helper (MP-08.2)

It acts on the pelvis's centre during step `n` and is computed from the states at the **start** of
that step and the track at the same time, `n·dt`. `clamp` of a vector shortens it and keeps its
direction.

| | Formula |
|---|---|
| Upward force | `clamp(stiffness · (hip_height − y) − damping · v_y, 0, max_up_force)`: it lifts and never pulls down |
| Sideways force | `clamp(side_stiffness · Δp + side_damping · Δv, max_side_force)`; `Δp`, `Δv` are the horizontal differences, track minus pelvis |
| Upright torque | `clamp(upright_stiffness · e + upright_damping · Δω, max_upright_torque)`; `e` is the rotation vector of track · inverse(pelvis) in world axes, at most π long, `Δω` the difference of the angular velocities |

- `y` is the pelvis's height above `y = 0`, also on bumps. `hip_height` does not follow the clip's
  bobbing (4 to 5 cm); the spring lets the body bob.
- The torque follows tilt **and** heading (§3.1).
- The three limits are independent: one at its limit does not change the others. A limit of 0
  switches its part off.
- A scene without `helper` has none.
- A pelvis that is not finite gives no wrench; the caller ends the episode (§5.5).
- **Safe damping.** The code does not refuse a scene for its damping, since the bound depends on the
  body. The README of the crate and `scene.md` give the measured range (§3.1), and all our scenes use
  1000 N·m/rad and 20 N·m·s/rad.

### 5.4 Shoves (MP-08.3)

In the steps `start_step` to `start_step + steps − 1` the named part gets `force` as a `Push`. Shoves
that overlap add up. An unknown part is already refused by `check_with_body`.

### 5.5 Running a scene

`episode::run(&scene, &body, &clips, &settings, …)` steps the world and returns the `Episode` for the
metrics and the `Reference`: the poses of the track, with `part_poses`, at `(n+1)·dt` for every step
with a pose. It ends the episode

- with `Fell` at the step in which `FallRule` finds the fall;
- with `Stopped` at the first step with a value that is not finite; the metrics count it as broken;
- else with `Finished` after `scene.steps`.

The header's `controller` is `clip motors and helper, no learning`; `clips` has the hashes;
`conditions` has the point of the sweep.

### 5.6 `motion sweep` (MP-08.4, MP-08.5)

```text
motion sweep --plan scenes/r1.sweep.ron --out docs/results/r1.json
             [--data data] [--recordings runs/r1] [--strikes runs/r1/strikes]
             [--internal-pgs-iterations <n>]
```

**The plan file** `scenes/r1.sweep.ron` is read by this command only and is no contract, like P03's
joint map. Unknown keys are refused and it has a `version`. It holds the scenes of the grid, the
other scenes to run at the best setting, the punch scene with its first start and number of starts,
and the values of the grid:

| Setting | Values |
|---|---|
| `hip_height` | 0.90, 0.95, 1.00 m |
| `stiffness` | 2000, 10000 N/m; `damping` is a tenth of it |
| `max_up_force` | 300, 400, 450, 500, 700 N (44 to 102 % of the weight) |
| `max_side_force` | 200, 400 N |
| `max_upright_torque` | 200, 400 N·m |

That is 120 settings. `side_stiffness` 2000, `side_damping` 200, `upright_stiffness` 1000 and
`upright_damping` 20 are the same everywhere and come from the scenes. The ranges come from the
probe, so that both falling and staying up are in the grid. **The grid is not changed after the first
full run**; if the best setting lies at its edge, the PR says so.

**1. The grid.** Every setting runs on the five scenes `walk-bumps-1` to `-5`, 30 s each.

- **Stays up:** no fall and no broken episode in the five scenes.
- **Keeps pace (shown):** `pelvis_drift` over the five scenes is below 50 cm. The umbrella does not
  define it; 0.5 m is where PHC and MaskedMimic call a motion failed, there for the joint error.
- **Best setting:** the lowest `helper_share` among those that do both; the first in the order of the
  grid wins a tie. This is "the best R1 setting" of R3 and the start of P10.
- When no setting does both, the file says so with `usable_settings` = 0, and the steps below use the
  setting with the longest `measured_time` **(call)**.

**2. The punches.** The scene `walk-punch` runs 100 times at the best setting, with the second clip
starting at step 60, 61, … 159. The walk's cycle is 61.5 steps, so every phase of it is covered. The
ground is flat, so that only the step of the walk differs **(call)**. Each run ends with its punch.

- Each run has one attempt for `right_hand`: from the end of the blend-in to the start of the
  blend-out, so that a blend is never taken for a strike (§3.1). A fall before it is a miss.
- `--strikes` writes the 100 strike reports.
- **The clip's own peak** comes from the same detector and the same attempt, on an episode made of the
  punch clip alone, with its poses and velocities from `part_states` and no physics.

**3. The other fixed scenes** (§5.8) run once at the best setting. With `--recordings` the ten fixed
scenes at the best setting are written as episodes for P11, under the names of the scenes.

**The values,** with `question: R1`:

| Values | Conditions |
|---|---|
| everything P07 computes, over the five scenes together | the five settings of the grid |
| `usable_settings` (`count`), `best_helper_share` (`%`) | none; the second only when there is one |
| everything P07 computes, per scene, for the ten fixed scenes at the best setting | `scene`, the five settings |
| everything P07 computes over the 100 punches | `scene`: `walk-punch-starts`, the five settings |
| `clip_peak_limb_speed` (`m/s`), `peak_limb_speed_share` (`%`: peak of the doll over the clip's) | the same, `part` |

**One new metric (shown),** in `motion-metrics`: `helper_side_share` in %, the mean length of the
helper's horizontal force over the body's weight. It has no limit. It stands beside `helper_share`
because that number does not show what the helper pulls sideways.

- Episodes run in parallel with `rayon`, one job each, and the values are the same for any number of
  threads. Only the totals of an episode are kept.
- 600 episodes of 30 s take a few minutes on 8 cores by the probe's step times; every session can run
  it, and nothing is left under "Runs for Jann" but the Windows run.
- An existing `--out`, recording or report is not overwritten, and everything is checked before the
  first step, clips included. A missing clip says to run `motion fetch-clips`.

### 5.7 Settling `internal_pgs_iterations`

P02 asked for this before P09 trains, because the setting is part of every policy.

1. A second plan file, `scenes/pgs.sweep.ron`, has the same scenes and **one** setting, named here in
   advance: `hip_height` 0.95, `stiffness` 10000 with `damping` 1000, 500 N up, 400 N sideways,
   400 N·m. So the punches run at that setting whatever its result, and the best setting of each
   number of iterations cannot hide the difference.
2. The build runs it with 1, 2, 4 and 8 iterations, and `motion bench` for the step time, which gets
   the same option, on one machine with nothing else running. The files go to `runs/`. The PR has a
   table: joint error, helper share, peak fist speed over the clip's, spread, step time, and beside it
   what P02 found for the elbow under load (0.81 rad with 1, 0.39 with 4, 0.20 by the body file).
3. **Jann decides**, in a small `docs/` PR with a decision. The recommendation of this spec, to be
   confirmed by those numbers: 4, since the punch then follows its clip and a step costs about a
   fifth more.
4. If it is not 1, `settings::standard()` changes, in the build PR or, when the decision comes later,
   in a small PR after it. The test `the_standard_settings_are_those_of_g1` compares this one key with
   Rapier's default; it then compares it with the decided number. That is a changed setting, not a
   weaker test.
5. **R1 comes last.** Its file names a commit of `main`, so `motion sweep --plan scenes/r1.sweep.ron`
   runs after the build PR and the decision are merged, by the build session on its machine, and the
   file goes to `main` in a `docs/` PR of its own. P10 starts from that file. A run on Windows is a
   check that the command works there and is not committed.

**The motors' gains stay those of the body file.** No gain is tuned in this phase.

### 5.8 The fixed scenes

`scenes/`, written by hand. They are the "fixed scenes" of R1, R3 and MP-11.1, ten in all, so they do
not change after the first full run. All use `bodies/human.body.ron`, friction 0.8, the pose `Clip`,
`yaw` 0, `clips/walk.clip.json` as base, a start at (0, −25), and the helper of §5.7 step 1 with the
fixed springs of §5.6. The walk covers about 48 m in 30 s. The ground of a bumpy scene has `height`
0.05, `cell` 0.25 and `size` 80.

| Scene | Ground | Steps | Besides |
|---|---|---|---|
| `walk-flat` | flat | 1800 | |
| `walk-bumps-1` … `-5` | bumpy, ground seeds 1 … 5 | 1800 | |
| `walk-shoves-1` … `-3` | bumpy, ground seeds 6 … 8 | 1800 | shoves below |
| `walk-punch` | flat | 270 | `clips/cross_right.clip.json` from step 120 |

`seed` is the ground seed, and 0 on flat ground. **Shoves:** on `chest`, 6 steps (0.1 s) each, as
`start_step: (x, z)` in N, `y` = 0:

| Scene | Shoves |
|---|---|
| `walk-shoves-1` | 220: (−920, 80); 477: (200, −590); 852: (480, 720); 1041: (370, −830); 1449: (70, −200) |
| `walk-shoves-2` | 467: (350, 940); 672: (−910, −80); 1053: (−290, −370); 1415: (580, 380); 1724: (−530, −90) |
| `walk-shoves-3` | 251: (490, −460); 613: (290, 670); 797: (910, −50); 1047: (190, −1030); 1478: (−470, −390); 1703: (−550, 500) |

They were drawn once at random: 3 to 8 s apart, in any direction, 0.3 to 1.5 m/s for a body of
69.9 kg, the range of P09 **(call)**.

### 5.9 `motion measure`

P07 left two things to this phase:

- **The reference.** `joint_error` and `pelvis_drift` are computed for scenes with clips, against the
  track of §5.1 and §5.2, so later clips count too. The clips come from `--data` (default `data`) and
  must have the hash in the episode's header. `motion-metrics` still does not depend on
  clips: its `measure::Request` gets a way for the caller to supply the reference of an episode, and
  episodes that were never files.
- **Without `--episodes`** the command simulates each scene once with its own helper and measures
  that.

## 6. The contract change

Scene format, **version 2**, in a small PR of its own that comes first in the build and waits for
Jann (`CLAUDE.md`, "Parallel sessions", 4). Page, code, example and tests change together.

- `helper` gets two required keys: `side_stiffness` (N/m) and `side_damping` (N·s/m), 0 or more.
- The page says what §5.2 decides about later clips and bumps, in place of "left to P08", and gives
  the formulas of §5.3 and the measured safe damping.
- Episodes hold a scene, so the example episode is written again. **The episode format stays at
  version 1 (call):** its own keys do not change, and an older episode is refused with the version of
  its scene. No episode is kept anywhere but the example.

## 7. How each criterion is proven

CI has no clips (G8), so the tests make a synthetic cyclic walk and a synthetic punch for the human
body and say so. Tests with the real clips are marked `#[ignore = "needs data"]` and run in the build
session.

| AC | Tests |
|---|---|
| MP-08.1 | The targets of step `n` are angle and velocity of the clip at `(n+1)·dt`, for the walk, during a blend and after it; the velocity is the derivative of the angle's rotation. The doll in the air without gravity, its pelvis held by a strong helper, follows a slow clip within a tolerance set in the plan, and follows it worse without target velocities |
| MP-08.2 | Each formula against numbers worked out by hand; each limit reached alone, the other two parts unchanged; a pelvis above its target is not pulled down; a limit of 0; no `helper`; the wrench in the recorded step is the one computed; a scene's value reaches the wrench |
| MP-08.3 | Pushes exactly in the steps of the schedule and not one before or after; two that overlap; a shove changes the body's momentum by force times time in the air |
| MP-08.4 | The binary runs a small plan on short synthetic scenes; the file passes `results::load`, has `question` R1 and every value of §5.6 for every point; the best setting is right for made-up points, also with none usable and with a tie; one and four threads give equal values |
| MP-08.5 | 100 starts over a synthetic walk give 100 valid strike reports, each with its attempt; legs and root equal those of the walk alone at every step; the chest's world rotation equals the punch clip's while the weight is 1 and the spine is within its limits, and beyond them the spine stands at its limit |

Also: two runs of a scene are equal bit for bit (G3); `helper_side_share` on a synthetic episode with
a known answer.

**Before the PR:** the full sweep on the real clips, into `runs/`. The session replays the ten
recordings in the viewer and says in the PR what they look like. The grid is fixed from then on.

## 8. Interfaces for other phases

| Phase | Uses |
|---|---|
| P09 | nothing of `motion-drive` is needed; the decision of §5.7 |
| P10 | `track` (pose, targets, reference), `helper` with limits that change during training, `shoves`, `episode::run`; the best setting from `docs/results/r1.json`; the ten scenes |
| P11 | the values of §5.6, the recordings of `--recordings` |
| P12 | the layering of §5.2 and the attempts of §5.6 |

**Contracts used:** scene (changed, §6), body, clip, episode, strikes, results, `angles`,
`kinematics`. **Agreements with other sessions:** none was active.

**For P10:** the three shove scenes last 1.5 minutes together. "At most 1 fall per 10 simulated
minutes" needs more time than that, so P10 has to say how it reaches it.

## 9. Risks

| Risk | Handling |
|---|---|
| R1 comes out "good" on the helper share while the walk looks bad | Joint error, sliding and `helper_side_share` stand beside it, and the PR describes the recordings. The limits stay |
| The probe chose the ranges of the grid | Said here; the grid and the scenes are fixed before the first full run |
| The peak fist speed depends on `internal_pgs_iterations` | §5.7 settles it before the R1 file is made, at a setting named in advance |
| Clamping the spine changes how the punch starts, depending on the step of the walk | At the hit the spine is far from its limits; the probe's spread was 4 to 5 % with and without |
| The helper chatters with other bodies or settings | Safe range in the README; a test runs our scenes' springs and bounds the change of torque from step to step |
| Joint gaps are larger here than in P02: the 99th percentile was 18 to 40 mm on bumps, against 10 mm there for a falling doll | MP-02.5 is about falling and still holds. The PR reports the gaps; if they show in the recordings, it goes under "Needs Jann" |
| Feet of the clip dip up to 4 cm into the ground (P03) | Not corrected; it is part of what a body without learning has to deal with, and R3 starts from the same clip |

## 10. Review Focus

The inputs most likely to break this phase:

- A `yaw` other than 0 with a punch, with shoves (which stay in world axes) and with the sideways
  force; a turn of the pelvis near 180° from the track.
- A punch at step 0, one that is still playing when the scene ends, one with `from`, two punches that
  overlap, one shorter than its two blends.
- Quaternions of opposite sign in a blend; a velocity at the edges of a blend and of a clip.
- A pelvis that is not `parts[0]`; a body without feet, or with two joints from the pelvis to the
  upper body; joints listed child first.
- Off-by-one: targets at `(n+1)·dt`, helper at `n·dt`, reference at `(n+1)·dt`, the first and last
  step of a shove.
- A NaN in the pelvis; a doll that leaves the bumpy ground.
- A grid with one value per setting, an empty list, the same value twice; no usable setting; all
  punches missed.
- A clip whose hash differs from the header's; a missing `data/`; paths with spaces and `\`.
- Results that depend on the order in which threads finish.

## 11. Left to the plan

The order of tasks after the contract PR, exact Rust names, the shape of the plan file, tolerances of
the tracking tests, the texts of errors, and how the tests are split into files.
