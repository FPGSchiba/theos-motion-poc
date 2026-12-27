# motion-bridge

The Python package `motion_bridge`: steps a batch of Rust environments with one call per step,
following the Gymnasium vector-environment rules. The Rust side (`motion_bridge_native`) is a PyO3
extension around `motion-env`, built by maturin through uv; its module `motion_bridge._native` is
private. Python: `gymnasium`, `numpy`.

A new task is one line in `TASKS` of `src/tasks.rs`: a name and a factory; the crate of the task
becomes a dependency of this crate. The `cache-keys` of both extensions watch every `.rs` file below
`crates/` (`../**/*.rs`, which covers build scripts too; the older pattern `../*/src/**/*.rs` was
seen to match nothing with uv 0.13.10 on Windows), so uv builds again after a change; `tests/bridge/test_package.py` asks uv itself.
(`motion-bridge-standin` has its own test-only list.) `src/errors.rs` is the one place that maps
errors to Python exceptions. The bench of the bridge is `tests/bridge/bench.py`; see
`motion-bridge-standin`.

Shipped tasks: `standing`, `imitation` and `strike` (crate `motion-tasks`). `make_task(num_envs, task,
settings, threads=None, level=None, levels=None)` writes a mapping of settings as JSON and calls `make`; a
trainer config uses it as `factory = "motion_bridge:make_task"` with `[env.args] task = "standing"`. With
`level` and `levels` (both or neither) it adds the key `curriculum = {"level": k, "levels": n}` to the
settings; `imitation` and `strike` need it, `standing` refuses it, and settings that already have the key
are a `ValueError`. The trainer passes them when its config has a `[curriculum]` table.
