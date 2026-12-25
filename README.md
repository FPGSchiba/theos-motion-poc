# theos-motion-poc

A proof of concept: can a physically simulated character in [Rapier](https://rapier.rs), trained with
PPO inside Rapier, follow animation clips, survive shoves, and need clearly less invisible help than an
untrained one? It answers that question for [Theos-Engine](https://github.com/FPGSchiba/Theos-Engine) and the
game *Tower of Theos*. It is not a library.

**Status:** being set up. See `docs/status.md`.

Built by Claude Code with superpowers, phase by phase, under the rules in `CLAUDE.md`. The phases, their
acceptance criteria and the questions the PoC answers are in `docs/specs/00-umbrella.md`.

## Setup

On a fresh clone, with [rustup](https://rustup.rs) installed:

1. `rustup toolchain install` installs the toolchain of `rust-toolchain.toml`.
2. `cargo xtask tools --install` installs cargo-nextest and cargo-deny at the versions of
   `gate/tools.toml`, which takes some minutes, and says which version of
   [uv](https://docs.astral.sh/uv/) to get. uv fetches Python, ruff and pytest itself.
3. `cargo xtask tools` passes when every tool has its pinned version.

## Commands

| Command | What it does |
|---|---|
| `cargo xtask gate` | every check of `docs/gate.md` that needs no pull request, with the verdicts of CI |
| `cargo xtask gate --only <checks>` | some of them, comma separated |
| `cargo xtask ac-trace --phase PNN` | the acceptance criteria of a phase and their tests |
| `cargo xtask pr-watch <n>` | watches a pull request until it is merged or closed |
| `cargo run --release -p motion-cli -- bench --out <file>` | times a simulation step for 1, 9 and 30 dolls and writes a results file |
| `cargo run --release -p motion-cli -- sweep --plan <file> --out <file>` | runs the grid of helper settings, the punches and the fixed scenes of a plan and writes the results file of R1 |
| `cargo nextest run --workspace` | the Rust tests |
| `uv run pytest` | the Python tests |
| `uv run python tests/bridge/bench.py --out <file>.json` | the bench of the training bridge: steps per second of stand-in environments for 1 up to all threads, as a results file |

`xtask/README.md` lists every subcommand.

## Licence

Code: MIT. Motion data is never committed and keeps its own licence (`data/LICENSES.md`).
