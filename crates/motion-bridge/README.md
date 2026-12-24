# motion-bridge

The Python package `motion_bridge`: steps a batch of Rust environments with one call per step,
following the Gymnasium vector-environment rules. The Rust side (`motion_bridge_native`) is a PyO3
extension built by maturin through uv; it will depend on `motion-env`. Python: `gymnasium`, `numpy`.
