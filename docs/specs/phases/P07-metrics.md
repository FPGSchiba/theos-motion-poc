# P07 · Metrics — phase spec

Status: accepted when Jann merges this file · 24 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P07
Decision: `docs/decisions/0012-metric-definitions.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming. **(shown)** is a proposal he was shown
there and did not object to. **(call)** is a choice of this spec that he has not seen; correct it in
the review.

## 1. Goal

One place that turns recorded episodes into the numbers of the result questions, so that P08, P09,
P10 and P11 measure the same thing in the same way. The definitions are fixed before the first run.

**Not in this phase:** running a scene (P02, P08), sampling a clip and forward kinematics (P03),
judging a number against a limit (P11), the command of a result question (`motion sweep`,
`motion eval …`), and any plot.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-07 Metrics**
- MP-07.1 From episode records, the metrics compute: helper share (mean upward helper force over
  body weight), falls per simulated minute, mean joint position error against a clip, foot sliding
  while planted, and peak and spread of limb speed.
- MP-07.2 Strike reports are found in episode records as the P01 contract defines them.
- MP-07.3 Each metric has a test on a synthetic episode with a known answer.
- MP-07.4 `motion measure <scene list>` writes a results file.

## 3. State of the art

Checked on 24 Dec 2026 from the papers and pages linked here.

| Part | What exists | Finding | Choice |
|---|---|---|---|
| Joint error | [PHC](https://arxiv.org/pdf/2305.06456), [MaskedMimic](https://arxiv.org/pdf/2409.14393) | PHC reports both ways for unseen motion: 47.4 mm in the world, 30.9 mm relative to the root. MaskedMimic measures in the world: 31.3 mm (full tracker), 35.1 mm (MaskedMimic). Both call a motion failed when the mean error passes 0.5 m | Relative to the pelvis, as PHC's root-relative error; drift beside it |
| Fall | [DeepMimic](https://arxiv.org/pdf/1804.02717) §6.2 | Ends an episode when links such as the torso or head touch the ground; it cites others that use a height threshold | Both rules together |
| Foot sliding | [PhysDiff](https://arxiv.org/pdf/2212.02500) app. A, [Kimodo](https://research.nvidia.com/labs/sil/projects/kimodo/docs/benchmark/metrics.html) | PhysDiff: mean horizontal shift of foot joints that touch the ground in two frames in a row. Kimodo: toe speed below 5 cm of height. Both move with a rolling foot, since they have no contact points | PhysDiff's two-steps rule, on the real contact point |
| Noticed sliding | [Pražák et al. 2011](https://mprazak.info/assets/sca2011.pdf) | About 21 mm (backwards) and 84 mm (forwards) of foot shift **per footstep** | Millimetres per footstep |
| Strike settings | [Lead punch, 2022](https://pmc.ncbi.nlm.nih.gov/articles/PMC9798280/), [Olympic boxers, 2005](https://pubmed.ncbi.nlm.nih.gov/16183766/) | Peak fist speeds of about 6–9 m/s. No measured hand speed of a walking arm swing was found | §5.7 |
| Crates | crates.io searches for foot contact and motion capture | Readers of capture files and trackers, no metrics for simulated motion | Own code |
| Vector maths | `glam` 0.33 (MIT/Apache-2.0), `nalgebra` 0.35 | `glam` is already in the lock file through `rapier3d`; the quaternion functions of `motion-formats` are private | `glam`, the version in the lock file, in `f64` |
| Statistics | [`statrs`](https://github.com/statrs-dev/statrs) 0.19.1 (MIT) | A mean and a standard deviation are a few lines | Own code |

**Are we rebuilding something that exists?** No: the definitions follow published ones, and no crate
computes them from contacts. **Is the plan still the state of the art?** Yes; measuring sliding at
the contact point is stricter about what sliding is than the published measures.

## 4. Architecture

Jann chose on 24 Dec 2026.

| Option | Trade-off |
|---|---|
| **1. The whole episode in memory; each metric is a function over it (chosen)** | Simplest to write and test; the strike search looks ahead for free. About 5 MB per episode of 30 s |
| 2. Step by step: each metric is an object that takes one step at a time | Constant memory, and it could run during training; every metric manages its own state |
| 3. Python over exported data | Good for exploring; a second reader for episodes, and P08's sweep would depend on Python |

```text
episode file ──┐
               ├─> Episode ─> broken? ─> fall ─> cut ─> helper share, sliding, joint error ─┐
simulation ────┘                                  └──> strikes ─> peak, spread              ├─> values
(P08)               reference poses (P03) ────────────────────> joint error                 ┘
```

### 4.1 The crate

`crates/motion-metrics`, a library. It depends on `motion-formats`, `glam` and `thiserror`; never on
Rapier, the clip crate or a viewer. The reference poses are an input, so it can be built and tested
before P03 is merged.

| Module | Job |
|---|---|
| `episode` | `Episode`: header, steps and end in memory; built from an `EpisodeReader` or from collected steps |
| `broken` | finds the first step that cannot be measured (§5.1) |
| `fall` | finds the fall (§5.2) and with it the measured steps |
| `helper`, `sliding`, `joint_error`, `limb_speed` | one metric each |
| `strikes` | the detector of the P01 contract, and `DETECTION`, the settings of §5.7 |
| `totals` | adds up episodes of one point and turns the sums into `Measure` values |

- A metric gives **totals** for one episode, such as a sum and a count, and totals of two episodes
  can be added. A value is only computed from the totals of all episodes of a point. So a short
  episode weighs less than a long one **(shown)**.
- A new metric is one module and one line that registers it.
- Sums and geometry are in `f64`.

### 4.2 The command

`crates/motion-cli`, the binary `motion`, is shared with P02, P03 and P04. Jann chose its shape in
the brainstorming of P02: `clap`, one module `src/commands/<name>.rs` and one enum line per command,
and one shared helper for the command line, commit, `dirty` and machine of a results file. The first
build session creates it as a small PR of its own, by default P02. P07 adds
`src/commands/measure.rs`. If P07's build is first, it messages the others and creates the skeleton
if nobody has claimed it.

## 5. Definitions

Every formula uses the header's body, whose masses are those that were simulated. "Up" is +Y.
A state "at step −1" is the header's `start`.

### 5.1 Broken episodes (shown)

An episode is broken when a number the metrics read is NaN or infinite: in `start`, or in `parts`,
`helper` or `contacts` of any step, also after a fall. A rotation whose length differs from 1 by
more than 1e-2 counts as broken too **(call)**. This is checked first.

A broken episode adds nothing to any metric and is no fall. It is counted in `broken_episodes`, so
it stays visible and does not stop a sweep. Asking for its strikes is a typed error that names the
step. Attempts given for it still count, all as missed **(call)**: a spread over the punches that
worked would otherwise look better than it is, which is what `strikes.md` wants to avoid.

A file cut off by a crash (`Incomplete`) is not a broken episode but an error of the command: it was
never finished.

### 5.2 Fall and measured steps (shown)

The fall is the first step in which

- a part with the role `Pelvis`, `Chest` or `Head` has a contact with `Ground`, or
- the pelvis's centre is lower above the ground than half its height in the rest pose (`position.y`
  of the body file). The ground's height under it is 0 on flat ground, interpolated bilinearly from
  `ground::heights` on bumpy ground, and 0 outside the grid **(call)**.

Hands and knees on the ground are no fall. An episode that ends with `Fell` without such a step has
its fall at step `end.steps`, after its last step. An episode has at most one fall.

The **measured steps** are those before the fall, or all of them. Every metric uses only these. Its
measured time is their number times `dt`.

### 5.3 Falls per minute (shown)

Falls divided by the measured time in minutes, both summed over the episodes of a point.

### 5.4 Helper share (shown)

The mean over the measured steps of `max(0, helper.force.y) / (Σ mass · |gravity|)`. This is the
same share as in a strike report. A body in a world without gravity has no weight: a typed error.

### 5.5 Foot sliding (shown)

For each part with the role `Foot`:

- **Touching:** a step in which the part has a contact with `Ground`. There is no least impulse: a
  helper that carries most of the weight would otherwise hide the sliding.
- **Footstep:** a run of touching steps in which gaps of up to 2 steps are bridged, with at least 3
  touching steps. Shorter touches are no footstep, and their sliding is left out. A run that the
  start, the fall or the end of the episode cuts off counts as it is.
- **Slide of a step `n`**, when the foot touches in both `n − 1` and `n`: for each ground contact of
  step `n`, take the point of the foot that is at `contact.point` at the end of step `n`, and find
  where the same point of the rigid foot was at the end of step `n − 1`. The slide is the length of
  that displacement without its part along `contact.normal`. Several contacts are averaged with
  their impulses as weights. Step 0 never slides, since `start` has no contacts.
- **Slide of a footstep:** the sum over its steps, so the length of the way and not only the
  distance between its ends.

The metric is the sum of all slides divided by the number of footsteps, in mm. A rolling foot gives
almost 0 and a foot that pivots on the spot does not. The displacement comes from the positions and
not the velocities, because a solver may also correct positions **(call)**. For a body that only
stands, one footstep lasts the whole episode, and the number says little.

### 5.6 Joint position error (Jann: relative to the pelvis)

**Reference:** the caller gives, for each step, the position and rotation of every part of the clip
in the world at the time `(n+1)·dt`, or nothing when the clip has no pose there. A step without a
reference is not compared.

**A joint's position** is its anchor, carried by the child part: the child's centre plus its
rotation applied to `anchor − position` of the body file. Body and reference are treated alike.

**The error** of a joint in a step is the distance between its two positions after subtracting each
pose's own pelvis centre. Nothing is turned, so a wrong heading counts as an error. The metric is
the mean over all joints and all compared steps, in cm.

**The drift** is the horizontal distance between the two pelvis centres, as a mean over the compared
steps, in cm. It has no limit.

### 5.7 Strikes and limb speed

The detector finds exactly the strikes of `docs/contracts/strikes.md`, in the measured steps only.

- **Settings (shown),** the constant `DETECTION`, for 60 steps per second:

| Setting | Value | Why |
|---|---|---|
| `min_speed` | 3 m/s | Between a walking arm swing (about 2 m/s, our estimate) and a punch (6–9 m/s) |
| `min_gap` | 15 steps, 250 ms | One arm hardly punches twice in that time; judgement |
| `window` | 6 steps, 100 ms | Covers the last part of the extension; judgement |

  They are not changed after the first run. With attempts, as in R1 and R4, only `window` matters.
- **Attempts** come from the caller. An attempt that ends after the measured steps is searched only
  up to there; without a strike it is a miss. An attempt for a part that is missing or no `Striker`,
  or whose `last_step` is before its `first_step`, is a typed error.
- **A `Striker` that is also `Chest` or `Pelvis` (shown)** has no limb and no shoulder. The detector
  returns a typed error that names the part, also when other strikers are fine. The contract stays
  as it is, and the other metrics still work on such a body.
- A tip exactly at its shoulder has no direction, so that step does not extend.
- The first `window` steps are left out entirely: they are no strikes and they do not hide one
  **(call)**.
- Strikes in one step are ordered by the body's parts.

**Limb speed**, for each striker part over the strikes of all episodes of a point:

- **peak:** the mean of the strikes' speeds relative to the pelvis, in m/s;
- **spread:** the sample standard deviation (`n − 1`) of these speeds over their mean, in %, from 2
  strikes on;
- **momentum spread:** the same for the length of `momentum_change`, for R1's "which varies less".

The clip's own peak speed, which R1 needs, comes from the same detector over an `Episode` built from
the clip's poses and velocities. P08 does that.

## 6. The values

| Name | Unit | Conditions besides the point's |
|---|---|---|
| `episodes`, `broken_episodes`, `falls`, `footsteps` | `count` | |
| `measured_time`, `compared_time` | `s` | |
| `helper_share` | `%` | |
| `falls_per_minute` | `1/min` | |
| `foot_sliding` | `mm per footstep` | |
| `joint_error`, `pelvis_drift` | `cm` | |
| `strikes`, `attempts`, `missed_attempts` | `count` | `part` |
| `peak_limb_speed` | `m/s` | `part` |
| `peak_limb_speed_spread`, `momentum_change_spread` | `%` | `part` |

- Counts and times are always written, 0 included, so that nobody reads a mean without knowing what
  it covers. `attempts` and `missed_attempts` are written only when attempts were given.
- A value that cannot be computed is left out: no measured step, no footstep, no compared step, no
  strike. It is never written as 0.

## 7. `motion measure`

```text
motion measure <scenes>… --episodes <folder> --out <file> [--strikes <folder>]
```

1. **Scenes:** each argument is a scene file or a folder, which stands for every `*.scene.ron` in it
   in the order of the names **(call)**. So it needs no wildcards, which Windows does not expand.
   Two scenes with one name are an error.
2. **Episodes:** every `*.episode.msgpack` in the folder whose header names one of the scenes.
   Others are skipped with a log line. A scene without an episode is an error.
3. **Points:** the episodes with the same scene name and the same header `conditions` are one point.
   Its values carry these conditions, `scene` and `controller`, the text of the header, so that a
   file shows which policy its numbers belong to **(call)**. It is an error when the header's own
   conditions use the names `scene`, `controller`, `part` or `episode_commit`, when the episodes of
   a point have different controllers, or when two of them have the same header, since that is one
   run counted twice.

   **An episode must fit its scene (call).** The scene in its header may differ from the scene file
   only in `seed` and `helper`, and within a point only in `seed`; the bodies of a point are equal.
   Anything else is an error that names the episode: the scene file was edited after the run, or a
   sweep forgot to put a setting into `conditions`. So the command is for fixed scenes. An
   evaluation that randomises bodies, friction or shoves (P09) adds up its episodes with the crate
   itself.
4. **Reference (needs P03, see below):** the clips under `data/`, checked against the hash in the
   header, sampled and placed by P03's crate. A clip that is missing or has another hash is an
   error. When a scene has more than one clip, only the steps before the second one starts are
   compared, until P08 defines how clips are laid over each other.
5. **Results:** `physics` and the seeds come from the headers. All episodes must have the same
   physics settings and the same commit; the message names the keys that differ. `commit` and
   `dirty` are those of the measuring program. When the episodes come from another commit, every
   value gets the condition `episode_commit` **(call)**.
6. **Strikes** are searched without attempts, since a scene does not say what is a punch.
   `--strikes` writes one report per episode that is not broken. A body whose strikers have no limb
   (§5.7) gets no strike values and a warning; with `--strikes` it is an error.
7. An existing `--out` file is not overwritten. Nothing is written when there is an error.

**Without `--episodes`**, P08 lets the command simulate the scenes itself; until then the option is
required. No stand-in for the simulation is shipped: the tests write synthetic episodes to a
temporary folder.

**If P03 is not merged** when the rest is ready, P07 is finished without step 4: the umbrella gives
it no dependency on P03, and the joint error itself is built and tested on reference poses from the
tests. The command then leaves out `joint_error` and `pelvis_drift` and says so in a warning. Step 4
is added by P08 at the latest, which depends on both phases and needs it for R1's scenes. If P03
does not place clips in scenes after all, whoever adds step 4 writes that function, after
`scene.md`, "The start".

## 8. How each criterion is proven

| AC | Tests |
|---|---|
| MP-07.1, .3 | One synthetic episode per metric, built in code with an answer worked out by hand: a helper of a known share, also pulling down; a fall by contact, by height, on bumps, by `Fell` alone, and none; a foot dragged a known way, one that rolls, one that pivots, a gap of 2 and of 3 steps; a pose off by a known distance, moved as a whole (error 0, drift known) and turned; limb peaks with a known spread. Two episodes of different length in one point |
| MP-07.2 | One test per rule of the contract's definition: extending only, ties, `min_gap` exactly and one more, first `window` steps, attempts with and without a strike, momentum, shoulder, helper share. Every report passes `strike::validate`. A slow, plain version of the search agrees with the detector on random episodes |
| MP-07.4 | The binary runs on scenes and episodes in a temporary folder; the file passes `results::load` and holds the known values. One test per error of §7 |

Tests use a small synthetic body of their own with two feet and a striker, since the example doll of
the contracts has no feet. Clip tests use a synthetic clip; no motion data is needed.

## 9. Interfaces for other phases

| Phase | Uses |
|---|---|
| P08 | Step 4 of §7 if P07 finished before P03; `Episode` from collected steps, `DETECTION`, the detector with attempts, totals and values for `motion sweep`; adds simulating to `motion measure` |
| P09, P10 | the same for `motion eval`; the fall rule can end an episode, so that training and measuring agree |
| P11 | reads the names of §6 in results files |

**Contracts used:** `episode`, `strikes`, `scene`, `clip`, `body`, `results`, as written.
**Contract changes needed:** none.

**Agreements with other sessions** (Jann decided that with P02, and that with P03 is in its merged
spec; that with P04 is subject to the spec of P04):

- P02, P03, P04: the shape of `crates/motion-cli` and who creates it (§4.2).
- P03: owns the clip sampler, forward kinematics as a module of `motion-formats`, and the placing of
  a clip in a scene. Past the end of a clip that is not cyclic, the sampler gives no pose. Clip
  files hold only rotations the body's joints can take, so the joint error is against a pose the
  body can reach.
- P04: its recorder interface passes `&Step` and the end, and can feed several recorders. Collecting
  an `Episode` is one of them; the adapter lives with the caller.
- P02: the caller owns the loop, `step(&controls, &mut episode::Step)`, and a helper in
  `crates/motion-sim` runs a scene to its end with a callback. P08 builds simulating in
  `motion measure` on it.

## 10. Risks

| Risk | Handling |
|---|---|
| The error relative to the pelvis hides a body that leaves its path | `pelvis_drift` is always reported next to it |
| Every metric ends at the fall, so a body that falls at once looks good | `falls`, `measured_time` and `episodes` are always reported |
| The three strike settings are judgement | They are recorded in every report, and R1 and R4 use attempts |
| A foot that only skitters has no footstep, so its sliding is not seen | `footsteps` is reported; a walk with few of them is suspect |
| A foot touches in brief flickers and the count of footsteps is wrong | Gaps of up to 2 steps are bridged |
| The solver picks another point of the sole from step to step, so the difference of two `contact.point` values is not sliding | §5.5 follows one point of the rigid foot from step `n − 1` to `n` and never compares contact points. P02 records the point at the part's pose at the end of the step |

## 11. Review Focus

The inputs most likely to break this phase:

- An episode of 0 steps, one that falls in step 0, and one with fewer steps than `window`.
- NaN only in the last step, only in a contact, only in `targets` (not broken); a rotation of zeros.
- All episodes of a point broken: counts are written and nothing divides by 0.
- Two equal peaks exactly `min_gap` apart; a plateau; an attempt past the end or after the fall.
- A body without feet, without strikers, with a kicking foot (`Foot` and `Striker`), or with a
  `Striker` that is `Chest` or `Pelvis`.
- A pelvis outside the bumpy ground; a scene with `Bumpy` and height 0.
- A reference shorter than the episode, or with gaps.
- An episode whose scene was edited since; a sweep over the helper without `conditions`.
- Attempts for a broken episode.
- Paths with spaces and `\` on Windows; a folder without scenes; an episode without its `end`.

## 12. Left to the plan

The order of tasks, the exact Rust names and types, the shape of the totals, the texts of errors,
and how the tests are split into files.
