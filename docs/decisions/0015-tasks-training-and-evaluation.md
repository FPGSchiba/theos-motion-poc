# 0015 · Learning tasks in one crate, trained through `uv`, evaluated in Rust

## Status

proposed · 2026-12-26 · Jann chose the crate, the training command, the evaluation, the place of the
settings and the kind of shove in the brainstorming of P09; accepted when Jann merges the P09 spec
PR.

## Decision

- **One crate, `motion-tasks`,** holds every learning task (P09 standing, P10 imitation, P12 strike)
  as one module each, with the shared parts beside them: randomising a body and the ground, the shove
  schedule, the control delay and the body terms of an observation. A new task is one module, one
  line in `crates/motion-bridge/src/tasks.rs` and one line in each of `motion train` and `motion eval`.
- **`motion train <task>`** is a Rust command that starts P06's `uv run motion-train <config>` as a
  child process with `process-wrap` (a job object on Windows, a process group elsewhere), so the
  whole tree stops with it.
- **`motion eval <task>`** runs in Rust: `motion-policy` plays the exported ONNX policy, the task's
  own code steps the doll, and the command writes the results file and, on request, the episodes.
- **A task's settings** (ranges, rewards, episode length) are a table `[env.args.settings]` in the
  training config. `motion_bridge.make_task` turns it into the task's config text. The run folder's
  copy of the config is what `motion eval` reads.
- **A shove** of a given speed is a horizontal force on the chest for 0.1 s, `F = M · Δv / 0.1 s`
  with the body's mass, held as `shoves` of the episode's scene, as in P08's fixed scenes.

## Why

The tasks share most of what makes them hard to get right (randomisation, delay, observation), so
it is written once. Python stays the only trainer, and Jann still has one command. Evaluating in
Rust plays the very network the engine will play, is deterministic and can record episodes, which
the bridge cannot (decision 0010). Settings inside the training config travel with the run folder
by P06's byte-for-byte copy, so an evaluation cannot use settings other than the training's. A
force pulse needs no new simulation API or scene version, and matches the shoves R3 measures.

## Options considered

- One crate per task, or the tasks inside `motion-drive`.
- A named preset of the Python command only, or Python embedded in the CLI with PyO3.
- Evaluation in Python through the bridge with the PyTorch network.
- Settings in a separate RON file, or as constants in Rust.
- A shove as a change of every part's velocity in one step, as IsaacLab and MuJoCo Playground do.

## Consequences

- `motion-tasks` compiles every task; the bridge already depends on every task (decision 0010).
- `motion train` needs `uv` on the path, as the trainer always did.
- Copying a checkpoint folder alone is enough to play it (decision 0011), but `motion eval` needs the
  run folder for the settings and the training throughput.
- The shove's change of speed holds for the body as a whole only approximately; a test checks it.
