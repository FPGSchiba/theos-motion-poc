# motion-bridge

The Python package `motion_bridge`: steps a batch of Rust environments with one call per step,
following the Gymnasium vector-environment rules. The Rust side (`motion_bridge_native`) is a PyO3
extension around `motion-env`, built by maturin through uv; its module `motion_bridge._native` is
private. Python: `gymnasium`, `numpy`.

A new task is one line in `src/tasks.rs`: a name and a factory. `src/errors.rs` is the one place
that maps errors to Python exceptions. The bench of the bridge is `tests/bridge/bench.py`; see
`motion-bridge-standin`.
