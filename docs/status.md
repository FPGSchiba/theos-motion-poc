# Build status

Updated by Claude at every phase transition. Not a protected path.

States: `todo` → `spec-pr` → `spec-approved` → `in-progress` → `pr-open` → `done`.

| Phase | Name | Wave | State | Spec PR | Build PR |
|---|---|---|---|---|---|
| P00 | Foundation and gate | 0 | done | #2 | #3 |
| P01 | Contracts | 0 | done | #6 | #7 |
| P02 | Doll and world | 1 | spec-pr | #14 | |
| P03 | Clip pipeline | 1 | spec-pr | #11 | |
| P04 | Recorder and viewer | 1 | spec-pr | #12 | |
| P05 | Training bridge | 1 | in-progress | #15 | |
| P06 | PPO trainer | 1 | spec-pr | #16 | |
| P07 | Metrics | 1 | spec-pr | #10 | |
| P08 | Driven doll | 2 | todo | | |
| P09 | Standing task | 2 | todo | | |
| P10 | Imitation | 3 | todo | | |
| P11 | Comparison and answer | 4 | todo | | |
| P12 | Strike toward a target (optional) | 4 | todo | | |

## Active sessions

| Phase | Worktree | Branch | Owns | Uses |
|---|---|---|---|---|
| P05 (build) | `.worktrees/P05-training-bridge` | `phase/P05-training-bridge` | `crates/motion-env/**`, `crates/motion-bridge/**`, `crates/motion-bridge-standin/**`, `tests/bridge/**`; shared with P06: root `pyproject.toml`, `uv.lock`; gate PR #18 | `motion_formats::layout`, `::physics`, `::results`; `crates/motion-provenance` (P04) |
| P02 (refinement) | `.worktrees/P02-doll-and-world-spec` | `spec/P02-doll-and-world` | `docs/specs/phases/P02-doll-and-world.md`, decision 0007; planned for the build: `crates/motion-sim/**`, `bodies/**`, the skeleton of `crates/motion-cli`, `crates/motion-cli/src/commands/bench.rs`, `crates/motion-provenance/**` | contracts `body`, `scene`, `episode`, `results`; `angles` and `ground` of `motion-formats` |
| P07 (refinement) | `.worktrees/P07-metrics-spec` | `spec/P07-metrics` | `docs/specs/phases/P07-metrics.md`, `docs/decisions/0012-metric-definitions.md` | contracts `episode`, `strikes`, `scene`, `clip`, `body`, `results`; `crates/motion-formats` |
| P03 (refinement) | `.worktrees/P03-clip-pipeline-spec` | `spec/P03-clip-pipeline` | `docs/specs/phases/P03-clip-pipeline.md`, decision 0008; planned for the build: `crates/motion-clips/**`, `crates/motion-import/**`, `crates/motion-cli/src/commands/fetch_clips.rs`, `clips/**`, `data/LICENSES.md`, forward kinematics in `crates/motion-formats` (own PR) | contracts `clip`, `body`, `scene`; `bodies/human.body.ron` (P02) |
| P04 (refinement) | `.worktrees/P04-recorder-viewer-spec` | `spec/P04-recorder-viewer` | `docs/specs/phases/P04-recorder-and-viewer.md`, decision 0009, the advisory exceptions in `deny.toml` (own PR); planned for the build: `crates/motion-record/**`, `crates/motion-viewer/**`, `crates/motion-cli/src/commands/replay.rs` | contracts `episode`, `body`, `scene`; `part_poses` (P03); the skeleton of `crates/motion-cli` |
| P06 (refinement) | `.worktrees/P06-ppo-trainer-spec` | `spec/P06-ppo-trainer` | `python/motion_trainer/`, `tests/trainer/`, `crates/motion-policy/`; shared with P05: root `pyproject.toml`, `uv.lock` | contracts `layout` and `results` (physics settings); the vector environment of P05 |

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
