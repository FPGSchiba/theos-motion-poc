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
| P09 | Standing task | 2 | done | #43 | #44 |
| P10 | Imitation | 3 | in-progress | #47 | |
| P11 | Comparison and answer | 4 | todo | | |
| P12 | Strike toward a target (optional) | 4 | todo | | |

## Active sessions

| Phase | Worktree | Branch | Owns | Uses |
|---|---|---|---|---|
| P10 (build) | `.claude/worktrees/P10-imitation` | `phase/P10-imitation-walk` | `crates/motion-tasks`, `crates/motion-cli/src/commands/eval*`, `python/motion_trainer`, `configs/imitation.toml`, `layouts/imitation.v1.json`, `tests/tasks`; small additions to `crates/motion-metrics`, `crates/motion-drive`, `crates/motion-bridge` | all contracts, `scenes/`, `bodies/`, `docs/results/r1.json` |

## Result questions

| Question | Phase | State | Results file |
|---|---|---|---|
| R1 How far without learning? | P08 | answered | `docs/results/r1.json` |
| R2 Does PPO learn inside Rapier? | P09 | answered | `docs/results/r2.json` |
| R3 Does learning beat no learning? | P10 | open | |
| R4 Can a learned strike be timed? | P12 | open | |

## Runs for Jann

- P02, step time of the simulation (some seconds after the build), with nothing else running, on a clean
  checkout of `main`, from its root:
  `cargo run --release -p motion-cli -- bench --out docs/results/doll-step-time.json`. The file then goes
  to `main` in a small `docs/` PR that says which machine it was (P02 spec §6.7). No session could take
  it: other sessions kept the machine busy.

- P10, after the question of `foot_slide` under "Needs Jann" is settled: the full run of R3 (about 10 hours
  on the CPU, 472 million steps; the run folder is `runs/imitation`), from the root of a clean checkout of `main` with the clips fetched and nothing
  else running:
  `cargo run --release --locked -p motion-cli -- train imitation`.
  A stopped run goes on from its last checkpoint, and `--iterations <total>` trains longer (a multiple of 200):
  `cargo run --release --locked -p motion-cli -- train imitation --resume runs/imitation`.
  The log names the level and its success at every checkpoint. When it has ended, the numbers of R3, and the
  recordings of the ten fixed scenes for P11:
  `cargo run --release --locked -p motion-cli -- eval imitation --run runs/imitation --record runs/imitation-fixed-scenes --out docs/results/r3.json`.
  The file goes to `main` in a small `docs/` PR.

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
- P10: one probe of a reward weight is open, and the full run waits for it, since no setting changes for R3
  once that run has started. The feet still slide at the end of the smoke run, and all of it costs 0.17 of
  about 4 reward per step. The probe repeats the smoke run (13 minutes, about 2 GB) with the weight of
  `foot_slide` at 2.0 instead of 0.5. The rule was written before it ran and reads the training log alone:
  adopt 2.0 if the slide falls by at least a third, `joint_position` keeps 90 % and the success of the second
  segment loses at most 0.1; else keep 0.5. It was not a blind choice: the check of `motion eval imitation` on
  the smoke run had already shown 94 mm of sliding per footstep on the fixed walks (limit 20 mm). The system
  stopped the probe for lack of memory. Either Jann lets a session run it, or 0.5 stays.
- P10: R2 is answered with 69 of 100 survivals (limit 95). PPO learns in Rapier, so R2 no longer stands in
  the way of the full run of P10, which still waits for the question above. Its last levels ask for the
  same without a helper: it may stop rising before level 12. The result is then the last level that was
  passed, as the spec says.
