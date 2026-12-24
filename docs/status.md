# Build status

Updated by Claude at every phase transition. Not a protected path.

States: `todo` → `spec-pr` → `spec-approved` → `in-progress` → `pr-open` → `done`.

| Phase | Name | Wave | State | Spec PR | Build PR |
|---|---|---|---|---|---|
| P00 | Foundation and gate | 0 | pr-open | #2 | #3 |
| P01 | Contracts | 0 | todo | | |
| P02 | Doll and world | 1 | todo | | |
| P03 | Clip pipeline | 1 | todo | | |
| P04 | Recorder and viewer | 1 | todo | | |
| P05 | Training bridge | 1 | todo | | |
| P06 | PPO trainer | 1 | todo | | |
| P07 | Metrics | 1 | todo | | |
| P08 | Driven doll | 2 | todo | | |
| P09 | Standing task | 2 | todo | | |
| P10 | Imitation | 3 | todo | | |
| P11 | Comparison and answer | 4 | todo | | |
| P12 | Strike toward a target (optional) | 4 | todo | | |

## Active sessions

| Phase | Worktree | Branch | Owns | Uses |
|---|---|---|---|---|
| P00 | `.worktrees/P00-foundation-and-gate` | `phase/P00-foundation-and-gate` | root config files, `.cargo/`, `.config/`, `.github/`, `crates/.gitkeep`, `gate/`, `xtask/`, `tests/`, `docs/gate.md`, `docs/plans/P00-foundation-and-gate.md` | theos-editor `857780e` (read-only) |

## Result questions

| Question | Phase | State | Results file |
|---|---|---|---|
| R1 How far without learning? | P08 | open | |
| R2 Does PPO learn inside Rapier? | P09 | open | |
| R3 Does learning beat no learning? | P10 | open | |
| R4 Can a learned strike be timed? | P12 | open | |

## Runs for Jann

None yet.

## Needs Jann

- Which walk and punch clips to use first (P03): 100STYLE has walks; punches may need Quaternius or
  an own recording.
- P00: review #3, add `approved` and squash-merge it by hand; `main` has no ruleset yet, so nothing
  else holds it back or merges it.
- P00: whether a push that changes only unprotected files should keep `approved`. Built as in
  theos-editor: every push that changes the pull request's diff removes it. Recommendation: keep.
- P00: the gate has not run in full on a Windows machine; the `windows` job of `platforms` stands in
  (phase spec §6.1). To run it: `cargo xtask gate`.
- P00: start the workflow `platforms` once by hand on `main` after the merge. Only a run of `main`
  saves the Windows and macOS caches; otherwise they wait for the weekly run.
- P00: after its build PR is merged, a go-ahead for `cargo xtask github apply`, which turns on branch
  protection, squash-only merges and auto-merge (phase spec §5.9).
- P05: by MP-00.7 a PR that changes only Rust does not run pytest, so a break in the bridge would show
  only on `main`. The same holds for P05 and P06 when a PR changes only configs, fixtures or layout
  JSON. Recommendation: settle it in P05's spec (P00 phase spec §8).
- P01: the check `results` must also run for docs-only changes, because `docs/results/` is a non-code
  path. The compiler asks for the decision in `runs_for_docs` of `xtask/src/scope.rs`; the
  table "When a check is not needed" in `docs/gate.md` §1 needs the same change.
