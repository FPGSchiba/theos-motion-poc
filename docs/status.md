# Build status

Updated by Claude at every phase transition. Not a protected path.

States: `todo` → `spec-pr` → `spec-approved` → `in-progress` → `pr-open` → `done`.

| Phase | Name | Wave | State | Spec PR | Build PR |
|---|---|---|---|---|---|
| P00 | Foundation and gate | 0 | done | #2 | #3 |
| P01 | Contracts | 0 | done | #6 | #7 |
| P02 | Doll and world | 1 | done | #14 | #29 |
| P03 | Clip pipeline | 1 | pr-open | #11 | #22 |
| P04 | Recorder and viewer | 1 | pr-open | #12 | #31 |
| P05 | Training bridge | 1 | pr-open | #15 | #21 |
| P06 | PPO trainer | 1 | done | #16 | #25 |
| P07 | Metrics | 1 | done | #10 | #24 |
| P08 | Driven doll | 2 | todo | | |
| P09 | Standing task | 2 | todo | | |
| P10 | Imitation | 3 | todo | | |
| P11 | Comparison and answer | 4 | todo | | |
| P12 | Strike toward a target (optional) | 4 | todo | | |

## Active sessions

| Phase | Worktree | Branch | Owns | Uses |
|---|---|---|---|---|
| P05 (build) | `.worktrees/P05-training-bridge` | `phase/P05-training-bridge` | `crates/motion-env/**`, `crates/motion-bridge/**`, `crates/motion-bridge-standin/**`, `tests/bridge/**`; shared with P06: root `pyproject.toml`, `uv.lock` | `motion_formats::layout`, `::physics`, `::results`; `crates/motion-provenance` (P04) |
| P03 (build) | `.worktrees/P03-clip-pipeline` | `phase/P03-clip-pipeline` | `crates/motion-clips/**`, `crates/motion-import/**`, `crates/motion-cli/src/commands/fetch_clips.rs`, `clips/**`, `data/LICENSES.md` | contracts `clip`, `body`, `scene`; `bodies/human.body.ron` (P02); the skeleton of `crates/motion-cli` (P04) |
| P04 (build) | `.worktrees/P04-recorder-viewer` | `phase/P04-recorder-viewer` | `crates/motion-record/**`, `crates/motion-viewer/**`, `crates/motion-cli/src/commands/replay.rs` | contracts `episode`, `body`, `scene`; `part_poses` (P03) |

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
  running (about 0.1 ms of work per environment and step, 1 to all threads).
- P03: `motion fetch-clips` and the gate have not run on a Windows machine; the `windows` job of
  `platforms` stands in, whose tests run the command's whole path against a local server and check that a
  clip is the same file as on macOS and Linux. To run it, from the root of the repository:
  `cargo run --release -p motion-cli -- fetch-clips`, then `cargo xtask gate`. The first run downloads
  7 MB and must leave `data/LICENSES.md` unchanged; every machine needs it once before P08 or P10
  plays the clips.
- P04: the gate and the viewer have not run on a Windows machine. To check both: `cargo xtask gate`,
  and `cargo run -p motion-cli -- replay docs/contracts/examples/fall.episode.msgpack`, which opens a
  window (it needs `uv`) and ends when the window is closed.
