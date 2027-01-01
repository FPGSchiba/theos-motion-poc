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
| P10 | Imitation | 3 | done | #47 | #49 |
| P11 | Comparison and answer | 4 | pr-open | #55 | |
| P12 | Strike toward a target (optional) | 4 | in-progress | #56 | |

## Active sessions

| Phase | Worktree | Branch | Owns | Uses |
|---|---|---|---|---|
| P11 | `.worktrees/P11-comparison` | `phase/P11-comparison` | `crates/motion-compare`; `compare*`, `replay.rs` and `outputs.rs` in `crates/motion-cli/src/commands`; `write_rrd` in `crates/motion-viewer` | `docs/results/r1.json` to `r3.json`, the contracts `results` and `episode`, `motion-metrics` |
| P12 | `.worktrees/P12-strike` | `phase/P12-strike-target` | `crates/motion-tasks`, `crates/motion-bridge/src/tasks.rs`, `crates/motion-metrics/src/aim.rs`, `crates/motion-drive/src/track*`, `eval*` and `train.rs` in `crates/motion-cli/src/commands`, `configs/strike.toml`; since P11's build is merged, R4 in `crates/motion-compare` and `compare.rs` | the contracts `clip`, `layout`, `scene` (version 3), `episode`, `strikes`, `results`; `docs/results/r1.json` |

## Result questions

| Question | Phase | State | Results file |
|---|---|---|---|
| R1 How far without learning? | P08 | answered | `docs/results/r1.json` |
| R2 Does PPO learn inside Rapier? | P09 | answered | `docs/results/r2.json` |
| R3 Does learning beat no learning? | P10 | answered | `docs/results/r3.json` |
| R4 Can a learned strike be timed? | P12 | open | |

## Runs for Jann

- P02, step time of the simulation (some seconds after the build), with nothing else running, on a clean
  checkout of `main`, from its root:
  `cargo run --release -p motion-cli -- bench --out docs/results/doll-step-time.json`. The file then goes
  to `main` in a small `docs/` PR that says which machine it was (P02 spec §6.7). No session could take
  it: other sessions kept the machine busy.
- P12, the full run of R4 (about 10 hours on the CPU with nothing else running; 452 million steps; the run
  folder is `runs/strike`), once the build PR of P12 is merged, from the root of a clean checkout of `main` with
  the clips fetched, in a terminal of its own:
  `cargo run --release --locked -p motion-cli -- train strike`.
  A stopped run goes on from its last checkpoint, and `--iterations <total>` trains longer (a multiple of 200):
  `cargo run --release --locked -p motion-cli -- train strike --resume runs/strike`.
  The log names the level (of 4) and its success at every checkpoint. When it has ended, the numbers of R4 (some
  seconds; `--record` keeps the policy's 100 episodes for the viewer):
  `cargo run --release --locked -p motion-cli -- eval strike --run runs/strike --record runs/strike-episodes --out docs/results/r4.json`.
  From the start of this run on, no weight, setting or strike of R4 changes.
  Once `r4.json` is written, the comparison runs once more with R4 in it (about 10 seconds), from the root of the
  main checkout on `main`, which has `runs/p08-fixed-scenes` and `runs/imitation-fixed-scenes`, with `r4.json` in
  its `docs/results`. Do step 1 of P11 below first: without `docs/results/look.json` the preference stays open.
  `cargo run --release --locked -p motion-cli -- compare --r4 docs/results/r4.json`.
  It overwrites `docs/results/comparison.json`, `docs/results/answer.md` and the pairs in `runs/comparison`, and
  nothing else. R4 gets three rows and its file in the page; the answer stays that of R2 and R3. Without `--r4` the
  page says that R4 was not measured, so every later run needs the option too. `r4.json`, `comparison.json` and
  `answer.md` then go to `main` in one small `docs/` PR, which a session can open.

- P11, the fifth measure of R3 and the answer of the PoC, once the build PR is merged. From the root of the main
  checkout on `main`, which has `runs/p08-fixed-scenes` and `runs/imitation-fixed-scenes`. On this machine a broken
  `uvx` in Python's `Scripts` folder is found first, so start with this line in the same PowerShell window:
  `$env:Path = "$HOME\.local\bin;$env:Path"`.
  1. `cargo run --release -p motion-cli -- compare look` shows the ten pairs in rerun, one after the other, and asks
     after each and once overall which doll is better (10 to 20 minutes). Close the viewer to get to the question.
     It writes `docs/results/look.json` only after a `y` at the end; `q` or Ctrl+C write nothing.
  2. `cargo run --release -p motion-cli -- compare` writes `docs/results/comparison.json`, `docs/results/answer.md` and
     the pairs in `runs/comparison` (about 10 seconds).

  The three files in `docs/results` then go to `main` in one small `docs/` PR, which a session can open.

## GitHub settings

`cargo xtask github apply` was run by Jann on 2026-12-24, before #3 was merged. `cargo xtask github
check` then reported no difference (MP-00.2, phase spec §5.9):

```text
pass  github
```

## Needs Jann

- P12: with the real clips the reference punch of `strike-094`, one of the 100 strikes of R4, peaks one step
  after its due step (6.900 against 6.899 m/s), while the P12 spec, §5.2, says the peak falls on the end of
  step `d`. The seed, the clip frames and the settings stay, since choosing them again would pick the
  strikes by hand. R4 allows one step, so the strike can still count as on time, with less room on the late
  side. Nothing to do unless you want the sentence of §5.2 corrected in a docs PR.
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
- P11: keep `runs/imitation` and `runs/imitation-fixed-scenes` in the main checkout. The second folder holds the
  recordings of the ten fixed scenes that P11 shows next to P08's; git ignores both.
- P11, the fifth measure of R3: on 2026-12-27 Jann compared P08 and P10 in rerun and clearly prefers P10
  ("looks sooo much better. And nearly like an animation"). Opened for that were `walk-shoves-1`, `walk-bumps-1`
  and `walk-flat`; the measure asks for all ten scenes, so P11 shows the other seven too. P08's recordings are in
  `runs/p08-fixed-scenes`, made with `motion sweep --recordings`.
