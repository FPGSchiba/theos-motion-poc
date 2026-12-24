# 0010 · The training bridge: one Rust environment at a time, new arrays each step

## Status

proposed · 2026-12-24 · chosen by Jann in the brainstorming of P05; accepted when Jann merges the
P05 spec PR.

## Decision

Python loads the Rust environments as an extension module (PyO3) and steps a batch with one direct
call. Every step fills new numpy arrays, which Python then owns; Rust keeps no reference.

A task implements the trait `Environment` of the crate `motion-env`: one environment, reset by a
seed, stepped with an action, with named reward terms. The bridge does the rest for all tasks:
threads, seeds, restarts in the same step, scaling of actions, and the check that no number is NaN
or infinite. Tasks reach Python through one list in `motion-bridge`.

The gate's check `python` runs for every pull request that touches code.

## Why

Physics takes about a hundred times as long as crossing between the languages, so safety is worth
more than a saved copy. New arrays cannot change under a trainer that keeps them. Seeds and threads
in one place mean that one test proves reproducibility for every task.

## Options considered

- One set of arrays, reused: a forgotten copy gives wrong training data without an error.
- The trainer's own buffers: leaves Gymnasium's interface and ties the bridge to the trainer.
- A separate process with shared memory: needs `unsafe` code, which G5 forbids.
- Tasks that step a whole batch, or a fixed split into physics and task.
- A Python module per task crate.
- For the gate: a list of Rust paths, or Rust-side tests only. Both leave a gap that nobody sees.

## Consequences

Dolls of different environments cannot share a Rapier world. The bridge crate depends on every task.
Every Rust pull request also builds the bridge and runs pytest. Episodes from the middle of a
training run cannot be recorded without a later addition to the trait.
