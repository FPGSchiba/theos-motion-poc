# motion-bridge

The Python package `motion_bridge`: steps a batch of Rust environments with one call per step,
following the Gymnasium vector-environment rules. The Rust side (`motion_bridge_native`) is a PyO3
extension around `motion-env`, built by maturin through uv; its module `motion_bridge._native` is
private. Python: `gymnasium`, `numpy`.

A new task is one line in `TASKS` of `src/tasks.rs`: a name and a factory; the crate of the task
becomes a dependency of this crate. When that crate, or one it uses, has a build script, add
`{ file = "../*/build.rs" }` to the `cache-keys` of both extensions, or uv misses a change of it.
(`motion-bridge-standin` has its own test-only list.) `src/errors.rs` is the one place that maps
errors to Python exceptions. The bench of the bridge is `tests/bridge/bench.py`; see
`motion-bridge-standin`.

Shipped task: `standing` (crate `motion-tasks`). `make_task(num_envs, task, settings, threads=None)` writes a
mapping of settings as JSON and calls `make`; a trainer config uses it as
`factory = "motion_bridge:make_task"` with `[env.args] task = "standing"`.
