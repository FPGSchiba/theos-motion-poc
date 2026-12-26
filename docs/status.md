# Build status

Updated by Claude at every phase transition. Not a protected path.

States: `todo` → `spec-pr` → `spec-approved` → `in-progress` → `pr-open` → `done`.

| Phase | Name | Wave | State | Spec PR | Build PR |
|---|---|---|---|---|---|
| P00 | Foundation and gate | 0 | done | #2 | #3 |
| P01 | Contracts | 0 | done | #6 | #7 |
| P02 | Doll and world | 1 | done | #14 | #29 |
| P03 | Clip pipeline | 1 | done | #11 | #22 |
| P04 | Recorder and viewer | 1 | done | #12 | #31 |
| P05 | Training bridge | 1 | done | #15 | #21 |
| P06 | PPO trainer | 1 | done | #16 | #25 |
| P07 | Metrics | 1 | done | #10 | #24 |
| P08 | Driven doll | 2 | done | #36 | #38 |
| P09 | Standing task | 2 | pr-open | #43 | #44 |
| P10 | Imitation | 3 | todo | | |
| P11 | Comparison and answer | 4 | todo | | |
| P12 | Strike toward a target (optional) | 4 | todo | | |

## Active sessions

| Phase | Worktree | Branch | Owns | Uses |
|---|---|---|---|---|
| P09 | `.worktrees/P09-standing-task` | `phase/P09-standing-task` | `crates/motion-tasks/**`, `crates/motion-bridge/src/tasks.rs`, `crates/motion-bridge/python/motion_bridge/__init__.py`, `crates/motion-cli/src/commands/{train,eval}*`, `configs/**`, `layouts/standing.*`, `tests/tasks/**`, `docs/plans/P09-standing-task.md` | contracts `body`, `scene`, `layout`, `episode`, `results`; `motion-sim`, `motion-drive`, `motion-metrics`, `motion-env`, `motion-policy`, `motion-record`, the trainer |

## Result questions

| Question | Phase | State | Results file |
|---|---|---|---|
| R1 How far without learning? | P08 | answered | `docs/results/r1.json` |
| R2 Does PPO learn inside Rapier? | P09 | open | |
| R3 Does learning beat no learning? | P10 | open | |
| R4 Can a learned strike be timed? | P12 | open | |

## Runs for Jann

- P02, step time of the simulation (some seconds after the build), with nothing else running, on a clean
  checkout of `main`, from its root:
  `cargo run --release -p motion-cli -- bench --out docs/results/doll-step-time.json`. The file then goes
  to `main` in a small `docs/` PR that says which machine it was (P02 spec §6.7). No session could take
  it: other sessions kept the machine busy.

- P09, the full run of R2 (about 3 hours on the CPU, 147 million steps; the run folder is `runs/standing`),
  from the root of a clean checkout of `main` with nothing else running:
  `cargo run --release --locked -p motion-cli -- train standing`.
  Then, when it has ended, the numbers of R2:
  `cargo run --release --locked -p motion-cli -- eval standing --run runs/standing --out docs/results/r2.json`.
  The file goes to `main` in a small `docs/` PR. To train on the GPU instead, copy `configs/standing.toml` with
  `device = "cuda"` and add `--cuda --config <copy>` to the first command.

## GitHub settings

`cargo xtask github apply` was run by Jann on 2026-12-24, before #3 was merged. `cargo xtask github
check` then reported no difference (MP-00.2, phase spec §5.9):

```text
pass  github
```

## Needs Jann

- P00: whether a push that changes only unprotected files should keep `approved`. Built as in
  theos-editor: every push that changes the pull request's diff removes it. Recommendation: keep.
- P00: start the workflow `platforms` once by hand on `main` after the merge. Only a run of `main`
  saves the Windows and macOS caches; otherwise they wait for the weekly run.
- P06: a short run on CUDA (GeForce GTX 5080), which no session can test:
  `uv run --no-group cpu --group cuda pytest tests/trainer/test_gpu.py --needs cuda`. A plain
  `uv run` afterwards puts the CPU build back.
- P07: the gate and `motion measure` have not run on a Windows machine; the `windows` job of
  `platforms` stands in, whose tests run the command on synthetic episodes. To run it: `cargo xtask gate`.
- P02: the gate and `motion bench` have not run on a Windows machine; the `windows` job of `platforms`
  stands in, whose tests run the command. To run them: `cargo xtask gate`, then
  `cargo run --release -p motion-cli -- bench --out bench.json` (delete the file afterwards).
- P05: the gate and the bench of the bridge have not run on a Windows machine; the `windows` job of
  `platforms` stands in, whose tests build and step the bridge. To run them on `main`:
  `cargo xtask gate`, then
  `uv run python tests/bridge/bench.py --out docs/results/bridge-windows.json` with nothing else
  running (1024 environments, about 0.1 ms of work each per step, 1 to all threads).
- P05: no results of the bench are committed for macOS either: the machine was never quiet enough
  while a session ran. The same command with `bridge-macos.json`, if the numbers are wanted; no
  criterion needs them.
- P03: `motion fetch-clips` and the gate have not run on a Windows machine; the `windows` job of
  `platforms` stands in, whose tests run the command's whole path against a local server and check that a
  clip is the same file as on macOS and Linux. To run it, from the root of the repository:
  `cargo run --release -p motion-cli -- fetch-clips`, then `cargo xtask gate`. The first run downloads
  7 MB and must leave `data/LICENSES.md` unchanged; every machine needs it once before P08 or P10
  plays the clips.
- P04: the gate and the viewer have not run on a Windows machine. To check both: `cargo xtask gate`,
  and `cargo run -p motion-cli -- replay docs/contracts/examples/fall.episode.msgpack`, which opens a
  window (it needs `uv`) and ends when the window is closed.
- P08: the rule for the best setting of R1 (lowest helper share among those that stay up and keep pace,
  decision 0013) picks a doll that does not walk. In the first full sweep it is 0.90 m, 2000 N/m, 450 N
  up: the share is 61 %, "good" by R1, but the hips sink to about 0.70 m, the feet trail behind and slide
  2.4 m per footstep, and the helper pulls sideways with 48 % of the weight. The fall rule only sees hips
  below 0.49 m. At the setting of §5.7 (0.95 m, 10000 N/m, 500 N) the hips stay at 0.88 m, the share is
  70 % and the feet slide 0.5 m, still without a step in front of the body. It is no error of the driving:
  with the feet in the air the legs follow the clip. Nothing was tuned. To decide: whether P10 starts from
  this setting and R3 compares with it, or whether "keeps pace" also needs a limit, for example on the
  joint error. Recommendation: keep R1 and its rule as they are and report the values beside it, and let
  P10's spec choose its start from the usable settings. The official R1 (`docs/results/r1.json`, 2 internal
  PGS iterations, Windows) picks the same setting with 32 usable: share 60.9 %, the feet slide 1.26 to
  1.48 m per footstep on the bumps and the helper pulls sideways with 43 % of the weight.
- P09: `motion eval standing` reads the body file named in the run's settings from the working folder, as
  spec §5.6 and §5.9 say. An edit of `bodies/human.body.ron` between Jann's full run and its evaluation changes
  the evaluation without a warning unless the number of axes changes (the layout check catches that). To
  decide: whether a later phase copies the body into the run folder. Recommendation: leave it for the full run
  of R2 (nothing edits the body before then) and let P10's spec decide.
