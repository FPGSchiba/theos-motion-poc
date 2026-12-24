"""The compiled module: private, use the names of `motion_bridge_standin`."""

from __future__ import annotations

from motion_bridge._native import NativeBatch

def make_batch(task: str, num_envs: int, config: str, threads: int | None) -> NativeBatch: ...
def check_conformance(config: str) -> None:
    """Raise `RuntimeError` with the violation when a stand-in breaks a promise."""

def write_bench(
    out: str,
    args: list[str],
    repo: str,
    seed: int,
    num_envs: int,
    steps_per_second: list[tuple[int, float]],
) -> None:
    """Write a results file of steps per second by threads, making its folder.

    Raise `ValueError` for values that do not validate (nothing is written), `OSError` when the
    file cannot be written and `RuntimeError` when the provenance of `repo` cannot be collected.
    """
