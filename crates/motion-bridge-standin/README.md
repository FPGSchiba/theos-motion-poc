# motion-bridge-standin

A stand-in environment for the tests and the bench of `motion-bridge`, built as its own extension
module (`motion_bridge_standin`) so both load side by side. Depends on `motion-bridge`; not used
outside tests. It simulates nothing: every number follows from the seed, the step and the action,
and its config makes episodes end, environments fail and steps take time (`work`).

`TASKS` in `src/lib.rs` lists the tasks of this test module only. A shipped task is one line in
`crates/motion-bridge/src/tasks.rs`, and the crate of the task becomes a dependency of
`motion-bridge`. Its config has the key `physics` (default `false`): `true` reports fixed synthetic
physics settings.

`write_bench` writes the results file of the bench (`motion-provenance` for where it came from,
`motion-formats` to validate and write it). The bench itself is `tests/bridge/bench.py`:

```text
uv run python tests/bridge/bench.py --out bench.json [--num-envs 1024] [--steps 200] [--max-threads N]
```

It steps batches of 1 up to all threads and writes `steps_per_second` by `threads`.
