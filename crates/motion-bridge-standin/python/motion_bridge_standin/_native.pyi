"""The compiled module: private, use the names of `motion_bridge_standin`."""

from __future__ import annotations

from motion_bridge._native import NativeBatch

def make_batch(task: str, num_envs: int, config: str, threads: int | None) -> NativeBatch: ...
def check_conformance(config: str) -> None:
    """Raise `RuntimeError` with the violation when a stand-in breaks a promise."""
