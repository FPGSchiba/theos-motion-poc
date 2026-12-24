# 0011 · rsl_rl behind our own training loop, policies played by one Rust crate

## Status

proposed · 2026-12-24 · chosen by Jann in the brainstorming of P06; accepted when Jann merges the
P06 spec PR. The number follows an agreement of the parallel sessions (5 + phase number).

## Decision

The trainer uses the PPO, networks and storage of rsl_rl, pinned to `==6.1.0`, inside a loop,
config, log and checkpoint format of our own. It accepts any Gymnasium vector environment and never
imports the bridge. Learning runs on the CPU, CUDA or Apple's MPS; physics stays on the CPU.

Every run resets its environments at each checkpoint with a seed derived from the run seed, so a
resumed run needs no saved environment state.

Rust plays policies through the crate `motion-policy`, which loads a checkpoint folder with `tract`
and refuses another layout or other physics settings.

## Why

R2 asks whether PPO learns inside Rapier. A mistake in a PPO of our own would look like a "no", so
the learning maths comes from code that others use. The loop is ours because rsl_rl's own cannot
reset environments at a checkpoint, and resuming exactly (MP-06.4) would otherwise need a saved
Rapier world.

## Options considered

- All of rsl_rl with its runner: less code, no exact resume, its formats for config and log.
- Our own PPO: full control, and every subtle bug ours.
- Stable-Baselines3: mature, but not aimed at this kind of task.
- LEAPP for the export: made for pipelines spread over many functions; ours is one network.
- The loader for policies inside the test of MP-06.3: P09 to P12 would each need it again.

## Consequences

An upgrade of rsl_rl is a deliberate step, in one module. Each checkpoint cuts off the running
episodes, so checkpoints should lie several episode lengths apart. Equal bits after a resume are
promised on the CPU only.
