# Build status

Updated by Claude at every phase transition. Not a protected path.

States: `todo` → `spec-pr` → `spec-approved` → `in-progress` → `pr-open` → `done`.

| Phase | Name | Wave | State | Spec PR | Build PR |
|---|---|---|---|---|---|
| P00 | Foundation and gate | 0 | done | #2 | #3 |
| P01 | Contracts | 0 | done | #6 | #7 |
| P02 | Doll and world | 1 | pr-open | #14 | #29 |
| P03 | Clip pipeline | 1 | spec-pr | #11 | |
| P04 | Recorder and viewer | 1 | spec-pr | #12 | |
| P05 | Training bridge | 1 | spec-pr | #15 | |
| P06 | PPO trainer | 1 | pr-open | #16 | #25 |
| P07 | Metrics | 1 | done | #10 | #24 |
| P08 | Driven doll | 2 | todo | | |
| P09 | Standing task | 2 | todo | | |
| P10 | Imitation | 3 | todo | | |
| P11 | Comparison and answer | 4 | todo | | |
| P12 | Strike toward a target (optional) | 4 | todo | | |

## Active sessions

| Phase | Worktree | Branch | Owns | Uses |
|---|---|---|---|---|
| P05 (refinement) | `.worktrees/P05-training-bridge-spec` | `spec/P05-training-bridge` | `docs/specs/phases/P05-training-bridge.md`, `docs/decisions/0010-in-process-training-bridge.md`, the Python project layout (with P06) | `motion_formats::layout`, `::physics`, `::results` |
| P02 (build) | `.worktrees/P02-doll-and-world` | `phase/P02-doll-and-world` | `crates/motion-sim/**`, `bodies/**`, `crates/motion-cli/src/commands/bench.rs` | contracts `body`, `scene`, `episode`, `results`; `angles` and `ground` of `motion-formats`; `crates/motion-cli` and `crates/motion-provenance` (P04 builds both) |
| P03 (refinement) | `.worktrees/P03-clip-pipeline-spec` | `spec/P03-clip-pipeline` | `docs/specs/phases/P03-clip-pipeline.md`, decision 0008; planned for the build: `crates/motion-clips/**`, `crates/motion-import/**`, `crates/motion-cli/src/commands/fetch_clips.rs`, `clips/**`, `data/LICENSES.md`, forward kinematics in `crates/motion-formats` (own PR) | contracts `clip`, `body`, `scene`; `bodies/human.body.ron` (P02) |
| P04 (refinement) | `.worktrees/P04-recorder-viewer-spec` | `spec/P04-recorder-viewer` | `docs/specs/phases/P04-recorder-and-viewer.md`, decision 0009, the advisory exceptions in `deny.toml` (own PR); planned for the build: `crates/motion-record/**`, `crates/motion-viewer/**`, `crates/motion-cli/src/commands/replay.rs` | contracts `episode`, `body`, `scene`; `part_poses` (P03); the skeleton of `crates/motion-cli` |
| P06 (build) | `.worktrees/P06-ppo-trainer` | `phase/P06-ppo-trainer` | `python/motion_trainer/`, `tests/trainer/`, `crates/motion-policy/`; shared with P05: root `pyproject.toml` (adds `[tool.uv.workspace]`), `uv.lock` | contracts `layout` and `results` (physics settings) |

## Result questions

| Question | Phase | State | Results file |
|---|---|---|---|
| R1 How far without learning? | P08 | open | |
| R2 Does PPO learn inside Rapier? | P09 | open | |
| R3 Does learning beat no learning? | P10 | open | |
| R4 Can a learned strike be timed? | P12 | open | |

## Runs for Jann

None yet.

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
- P05: the gate gap of MP-00.7 (a pull request that changes only Rust does not run pytest) is settled
  in P05's spec §6: `python` runs for every pull request that touches code. It needs a gate PR that
  changes the wording of MP-00.7, which P05's build session opens first and which waits for Jann.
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
