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
| P08 | Driven doll | 2 | pr-open | #36 | #38 |
| P09 | Standing task | 2 | todo | | |
| P10 | Imitation | 3 | todo | | |
| P11 | Comparison and answer | 4 | todo | | |
| P12 | Strike toward a target (optional) | 4 | todo | | |

## Active sessions

| Phase | Worktree | Branch | Owns | Uses |
|---|---|---|---|---|
| P08 | `.worktrees/P08-driven-doll` | `phase/P08-driven-doll` | `crates/motion-drive`, `scenes/`, `motion sweep`, `motion measure`, `motion-metrics::measure`, `PlacedClip` of `motion-clips`, the bench of `motion-sim`; the scene contract (version 2, merged with #37) | `motion-sim`, `motion-clips`, `motion-metrics`, `motion-record`, the other contracts |

## Result questions

| Question | Phase | State | Results file |
|---|---|---|---|
| R1 How far without learning? | P08 | open | |
| R2 Does PPO learn inside Rapier? | P09 | open | |
| R3 Does learning beat no learning? | P10 | open | |
| R4 Can a learned strike be timed? | P12 | open | |

## Runs for Jann

- P02, step time of the simulation (some seconds after the build), with nothing else running, on a clean
  checkout of `main`, from its root:
  `cargo run --release -p motion-cli -- bench --out docs/results/doll-step-time.json`. The file then goes
  to `main` in a small `docs/` PR that says which machine it was (P02 spec §6.7). No session could take
  it: other sessions kept the machine busy.

## GitHub settings

`cargo xtask github apply` was run by Jann on 2026-12-24, before #3 was merged. `cargo xtask github
check` then reported no difference (MP-00.2, phase spec §5.9):

```text
pass  github
```

## Needs Jann

- P00: whether a push that changes only unprotected files should keep `approved`. Built as in
  theos-editor: every push that changes the pull request's diff removes it. Recommendation: keep.
- P00: the gate has not run in full on a Windows machine; the `windows` job of `platforms` stands in
  (phase spec §6.1). To run it: `cargo xtask gate`.
- P00: start the workflow `platforms` once by hand on `main` after the merge. Only a run of `main`
  saves the Windows and macOS caches; otherwise they wait for the weekly run.
- P01: the gate has not run in full on a Windows machine; the `windows` job of `platforms` stands in.
  To run it on `main`: `cargo xtask gate`.
- P02: motors are softer under load than the body file says, because Rapier's default is one internal
  PGS iteration (`internal_pgs_iterations`, spec §6.1). The human's left elbow, arm free, 60 N·m: 0.81 rad
  instead of 0.20; with 4 iterations 0.39, with 100 exactly 0.20. Plain Rapier without our code does the
  same. Without load targets hold within 5e-6 rad. Kept as the spec says. Recommendation: P08 measures
  tracking and step time with 1, 4 and 8 iterations before it tunes gains, and a decision settles it
  before P09 trains, since the setting is part of every policy.
- P06: a short run on CUDA (GeForce GTX 5080), which no session can test:
  `uv run --no-group cpu --group cuda pytest tests/trainer/test_gpu.py --needs cuda`. A plain
  `uv run` afterwards puts the CPU build back.
- P06: the gate has not run in full on a Windows machine; the `windows` job of `platforms` stands in.
  To run it: `cargo xtask gate`.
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
- P08: `internal_pgs_iterations` has to be decided before P09 trains, since it is part of every policy
  (phase spec §5.7). Measured on macOS (Apple silicon) with `scenes/pgs.sweep.ron` and `motion bench`,
  nothing else running; the elbow is that of P02, whose body file asks for 0.20 rad:

  | Iterations | Step, 1 doll | Joint error on bumps | Helper share | Peak fist speed over the clip's | Spread | Elbow under load |
  |---|---|---|---|---|---|---|
  | 1 (now) | 0.095 ms | 11.1 cm | 69.9 % | 125 % | 7.2 % | 0.81 rad |
  | 2 | 0.118 ms | 11.0 cm | 70.6 % | 111 % | 3.7 % | not measured |
  | 4 | 0.166 ms | 14.0 cm | 71.0 % | 103 % | 3.9 % | 0.39 rad |
  | 8 | 0.265 ms | 14.9 cm | 71.1 % | 99 % | 3.8 % | not measured |

  The spec expected 4 at a fifth more time. The numbers do not confirm that: 4 costs 75 % more and follows
  the walk worse. Recommendation: 2, which takes most of the gain in the punch for 24 % more time and no
  loss in the walk. R1 is run after this decision.
- P08: the rule for the best setting of R1 (lowest helper share among those that stay up and keep pace,
  decision 0013) picks a doll that does not walk. In the first full sweep it is 0.90 m, 2000 N/m, 450 N
  up: the share is 61 %, "good" by R1, but the hips sink to about 0.70 m, the feet trail behind and slide
  2.4 m per footstep, and the helper pulls sideways with 48 % of the weight. The fall rule only sees hips
  below 0.49 m. At the setting of §5.7 (0.95 m, 10000 N/m, 500 N) the hips stay at 0.88 m, the share is
  70 % and the feet slide 0.5 m, still without a step in front of the body. It is no error of the driving:
  with the feet in the air the legs follow the clip. Nothing was tuned. To decide: whether P10 starts from
  this setting and R3 compares with it, or whether "keeps pace" also needs a limit, for example on the
  joint error. Recommendation: keep R1 and its rule as they are and report the values beside it, and let
  P10's spec choose its start from the 33 usable settings.
- P08: the gate, `motion sweep` and `motion measure` have not run on a Windows machine; the `windows` job
  of `platforms` stands in, whose tests run both commands on synthetic clips. To run them from the root
  of the repository, after `motion fetch-clips`: `cargo xtask gate`, then
  `cargo run --release -p motion-cli -- sweep --plan scenes/r1.sweep.ron --out r1-windows.json` (some
  seconds after the build; a check only, delete the file afterwards).
