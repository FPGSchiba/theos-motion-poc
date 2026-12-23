# theos-motion-poc — umbrella spec

Status: accepted when this file is merged by Jann · version 1 · 23 Dec 2026
Owner of architecture: Jann · Built by: Claude Code with superpowers

This spec defines the whole build as phases. Each phase runs one superpowers cycle:
**state-of-the-art check → phase spec → plan → subagent-driven build → final review loop → PR**
(`.claude/skills/motion-phase/SKILL.md`).

**Precedence:** this file > `docs/gate.md`, `CONTRIBUTING.md`, `docs/contracts/` > phase spec
(`docs/specs/phases/`) > plan (`docs/plans/`). A phase spec adds detail; it never changes an
acceptance criterion (AC) defined here. Changing an AC is an edit of this file and needs Jann's
approval.

**Background:** `docs/research.md` summarises the research this PoC rests on.

## 1. Goal

Answer one question with a working program: can a physically simulated human in Rapier, trained
with PPO **inside Rapier**, follow animation clips, survive shoves, and need clearly less invisible
help than the same body without training?

The PoC is throwaway. Its code should still be clean enough that the body format, the doll and the
contracts can later move into Theos-Engine.

### 1.1 Acceptance criteria and results are different things

- **Acceptance criteria** (`MP-NN.n`) say what the code must do. CI tests them. A phase is not done
  without them.
- **Result questions** (`R1`–`R4`, §4) say what the PoC wants to find out. A command measures them,
  often after a long training run that Jann starts, and writes them to `docs/results/`. A bad result
  is an answer, not a failed phase. No session tunes code or limits to make a result look better.

### 1.2 Out of scope

Game rules, spells, beats and stances; the engine's ECS; meshes and skinning; bodies other than the
human; climbing, riding, flight and water; online play; GPU physics; training in other simulators;
releases.

## 2. Global constraints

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

## 3. Phases

| Phase | Name | Depends on | Wave |
|---|---|---|---|
| P00 | Foundation and gate | – | 0 |
| P01 | Contracts | P00 | 0 |
| P02 | Doll and world | P01 | 1 |
| P03 | Clip pipeline | P01 | 1 |
| P04 | Recorder and viewer | P01 | 1 |
| P05 | Training bridge | P01 | 1 |
| P06 | PPO trainer | P01 | 1 |
| P07 | Metrics | P01 | 1 |
| P08 | Driven doll | P02, P03, P07 | 2 |
| P09 | Standing task | P02, P05, P06 | 2 |
| P10 | Imitation | P08, P09 | 3 |
| P11 | Comparison and answer | P10 | 4 |
| P12 | Strike toward a target (optional) | P08, P10 | 4 |

All phases of a wave can run in parallel sessions, each in its own worktree, once their
dependencies are merged. Phases of wave 1 build against the contracts of P01 and test with stand-ins
where the real part is another phase's; the stand-ins live in test code, never in shipped code.

---

### P00 · Foundation and gate

The repo skeleton and the gate of `docs/gate.md`, ported from theos-editor's xtask and trimmed. This
phase changes protected paths, so its PR waits for Jann.

**MP-00 Workspace, CI and gate**
- MP-00.1 The workspace builds and tests in CI on Linux; Windows and macOS run on every PR that
  touches code.
- MP-00.2 Every check of `docs/gate.md` §1 runs in a required status check on `main`; branch
  protection matches `docs/gate.md` §6.
- MP-00.3 `cargo xtask gate` gives the same verdicts as CI on Windows and Linux.
- MP-00.4 `approval` fails for a PR that touches a protected path without the label `approved` and
  passes once it is added; CI adds `needs-jann` to such PRs.
- MP-00.5 `ac-trace` fails for a phase AC without a tagged test, Rust or Python, and for a tag naming
  an unknown AC.
- MP-00.6 `pr-body` fails for a description missing a template section; `pr-title` fails for a
  title that is not a Conventional Commit ending with `(PNN)`, `(gate)` or `(docs)`; `commit-msg`
  fails when any commit of the PR is not a Conventional Commit.
- MP-00.7 `python` runs `ruff format --check`, `ruff check` and `pytest` through `uv`, and reports
  "not needed" when the PR changes no Python and no Python project file.
- MP-00.8 `cargo xtask pr-watch <n>` reports `GREEN`, `FAIL`, `BEHIND`, `CONFLICT`,
  `WAITING FOR JANN` or `MERGED` for a pull request.
- MP-00.9 `data/` is ignored by git, and `cargo xtask data-licences` fails when a file in `data/`
  has no entry in `data/LICENSES.md` or its SHA-256 differs.

### P01 · Contracts

The shared formats, written down in `docs/contracts/` and as code with validators. No physics, no
learning. This phase changes protected paths, so its PR waits for Jann.

**MP-01 Contracts**
- MP-01.1 Body file: a versioned RON format for a doll (parts, shapes, masses, joints, axes, limits,
  motor gains, roles such as foot or striker). A validator rejects a file with an unknown key, a
  joint that names a missing part, a non-positive mass or a limit outside ±π, and names the key.
- MP-01.2 Clip: a versioned format for joint rotations and root motion over time at a fixed rate,
  with its source and licence id. A validator rejects a clip whose joints are not in its skeleton.
- MP-01.3 Observation and action layout: a versioned description of every input and output of a
  policy, by name, size and units, exported as JSON. A test fails when the layout changes without a
  new version.
- MP-01.4 Episode record: a versioned format for one episode (per step: body states, motor targets,
  helper force, contacts, rewards), written and read back without loss.
- MP-01.5 Strike report: a versioned format for what a limb did at its speed peak (world velocity,
  velocity relative to the pelvis, change of momentum over a window, shoulder-to-tip direction,
  helper share at that moment, step).
- MP-01.6 Test scene: a versioned format for a fixed scene (body, ground, start pose, shove
  schedule, clip, seed, duration).
- MP-01.7 Results file: a versioned JSON format with the command, git commit, machine, Rapier
  version, physics settings and the measured values; `cargo xtask results-check` fails for a file in
  `docs/results/` that does not validate.
- MP-01.8 Every contract has an example file in `docs/contracts/examples/` that its validator
  accepts, and a test for each rejection it names.

### P02 · Doll and world

**MP-02 Doll and world**
- MP-02.1 A body file builds a doll in a Rapier world: one rigid body and collider per part, one
  joint per joint entry, motors with the file's gains and torque limits.
- MP-02.2 `bodies/human.body.ron` describes a human of about 70 kg with 15 parts, and passes the
  body file validator.
- MP-02.3 The world steps at 1/60 s with the settings of G1; flat ground and a bumpy ground of ±5 cm
  are available by scene.
- MP-02.4 Determinism: two runs of the same scene give identical states at every step (G3).
- MP-02.5 Falling on bumps for 10 s gives no non-finite value, and the 99th-percentile joint gap is
  below 10 mm.
- MP-02.6 `motion bench` measures step time for 1, 9 and 30 dolls and writes a results file.

### P03 · Clip pipeline

**MP-03 Clip pipeline**
- MP-03.1 A BVH file imports into a clip of the P01 format; a malformed file gives a typed error
  that names the line.
- MP-03.2 Retargeting maps a clip to a body file by a joint map, copies local rotations, and scales
  root motion by leg length.
- MP-03.3 The sampler gives target angles **and** target angular velocities for any time,
  interpolated, with looping for cyclic clips.
- MP-03.4 `motion fetch-clips` downloads or converts the clips named in a list into `data/` and adds
  their entries to `data/LICENSES.md`; it refuses a clip whose licence id is on the G8 list.
- MP-03.5 One walk clip and one punch clip from an allowed source play kinematically on the human
  body (positions only, no motors) and pass the clip validator.

### P04 · Recorder and viewer

**MP-04 Recorder and viewer**
- MP-04.1 A recorder interface takes episode steps; the simulation and the trainer depend only on
  the interface, never on a viewer.
- MP-04.2 A file recorder writes the episode record of P01; a rerun recorder shows bodies, contacts,
  helper force as an arrow and motor targets as a ghost pose.
- MP-04.3 `motion replay <episode>` opens a recorded episode in rerun.
- MP-04.4 Two episodes can be shown side by side, for the comparisons of P11.

### P05 · Training bridge

**MP-05 Training bridge**
- MP-05.1 Python steps a batch of N environments with one call per step, following the P01
  observation and action layout; tests use a stand-in environment.
- MP-05.2 Reset, step, termination and truncation follow the Gymnasium vector-environment rules.
- MP-05.3 The batch steps in parallel on the CPU; a bench writes steps per second for 1 to the
  number of cores to a results file.
- MP-05.4 Seeds given from Python make episodes reproducible (G3).
- MP-05.5 The bridge builds and runs on Windows and macOS.

### P06 · PPO trainer

**MP-06 PPO trainer**
- MP-06.1 A PPO trainer (clipped objective, GAE, observation normalisation, bounded actions) trains
  from a TOML config and writes checkpoints and a log to a run folder with the config, seed and
  commit.
- MP-06.2 On a toy control task it reaches a return named in the phase spec within a time limit a CI
  smoke test can run.
- MP-06.3 A policy exports to ONNX; Rust inference with `tract` matches PyTorch within 1e-4 on 100
  stored inputs.
- MP-06.4 A run can be resumed from its checkpoint and continues the same learning curve.

### P07 · Metrics

**MP-07 Metrics**
- MP-07.1 From episode records, the metrics compute: helper share (mean upward helper force over
  body weight), falls per simulated minute, mean joint position error against a clip, foot sliding
  while planted, and peak and spread of limb speed.
- MP-07.2 Strike reports are found in episode records as the P01 contract defines them.
- MP-07.3 Each metric has a test on a synthetic episode with a known answer.
- MP-07.4 `motion measure <scene list>` writes a results file.

### P08 · Driven doll

**MP-08 Driven doll**
- MP-08.1 Motors track the clip's target angles and target velocities.
- MP-08.2 A helper on the pelvis has three separate limits: upward force, sideways force and upright
  torque; each is a setting of the scene.
- MP-08.3 Shoves follow the scene's schedule as force for a time on a named part.
- MP-08.4 `motion sweep` runs a grid of hip target, helper spring and the three limits over the
  fixed scenes and writes the measures of R1 to a results file.
- MP-08.5 A punch can start at any step of a walk; 100 such starts give strike reports.

### P09 · Standing task

**MP-09 Standing task**
- MP-09.1 A task with reward, termination and randomisation (friction 0.4–1.2, mass ±15 %, motor
  strength ±15 %, control delay 0–33 ms, shoves of 0.3–1.5 m/s every 3–8 s) trains through P05 and
  P06 with no helper.
- MP-09.2 A smoke run of under 15 minutes shows a rising return in CI.
- MP-09.3 `motion train standing` and `motion eval standing` are the commands for Jann's full run and
  write the measures of R2.

### P10 · Imitation

**MP-10 Imitation**
- MP-10.1 A tracking task on the walk clip: reward for pose, velocity, end effectors and root, with
  a cost for helper force; the helper starts at the best P08 setting.
- MP-10.2 A curriculum moves from flat ground to bumps to shoves, by success.
- MP-10.3 `motion train imitation` and `motion eval imitation` are the commands for Jann's full run
  and write the measures of R3 on the same fixed scenes as P08.

### P11 · Comparison and answer

**MP-11 Comparison**
- MP-11.1 `motion compare` writes one report from the results of R1–R3: every measure of §4 with its
  limit and verdict, and the rerun recordings of the ten fixed scenes, P08 next to P10.
- MP-11.2 `docs/results/answer.md` is generated from that report and states the PoC's answer.

### P12 · Strike toward a target (optional)

**MP-12 Strike**
- MP-12.1 A task whose inputs include the target position and the seconds until the strike is due,
  varied 110–600 ms, with reward for fist position and speed near the due time only.
- MP-12.2 `motion train strike` and `motion eval strike` write the measures of R4.

## 4. Result questions

Limits are judgement unless a source is named. They are fixed here before the phases run and are not
moved afterwards.

**R1 · How far does a body get without learning?** (P08)

| Measure | Good | In between | Bad |
|---|---|---|---|
| Helper share while walking on ±5 cm bumps, settings where the doll stays up and keeps pace | below 70 % | 70–90 % | above 90 % at every setting, or never stays up |
| Standard deviation of peak fist speed over 100 punches from different walk steps | 3–12 % | 1–3 % or 12–20 % | below 1 % or above 20 % |
| Peak fist speed against the clip's own | at least 80 % | 50–80 % | below 50 % |
| Which varies less: peak speed or change of momentum | recorded, no limit | | |

**R2 · Does PPO learn inside Rapier?** (P09) Survives 95 of 100 shove episodes of 30 s without a
helper. Throughput in steps per second recorded.

**R3 · Does learning beat no learning?** (P10) All must hold on the fixed scenes:

| Measure | Pass |
|---|---|
| Helper share on bumps | at most half of the best R1 setting that stayed up |
| Falls | at most 1 per 10 simulated minutes, shoves every 3–8 s |
| Mean joint position error to the clip | below 5 cm (published trackers report 3–5 cm) |
| Planted foot sliding | below 20 mm per step (people notice less than 21 mm) |
| Jann looks at the ten fixed scenes, P08 next to P10 | prefers P10 |

**R4 · Can a learned strike be timed?** (P12) 99 of 100 strikes within 0.2 m of the target
(DeepMimic reached 99 % at 0.2 m with a task reward); speed peak within ±17 ms of the due time in 90
of 100; standard deviation of peak fist speed 3–12 %.

## 5. Later (not planned)

Other bodies (goblin, wolf, guardian), learned player control, a spell hook that reads strike
reports, moving the contracts and the doll into Theos-Engine.
