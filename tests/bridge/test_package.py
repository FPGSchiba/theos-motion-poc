"""The packages of the bridge: both extensions load, and uv knows every Rust input."""

from __future__ import annotations

import importlib
import tomllib
from pathlib import Path

import motion_bridge
import pytest

PACKAGES = ["motion_bridge", "motion_bridge_standin"]
ROOT = Path(__file__).resolve().parents[2]


def _resolve(crate_dir: Path, pattern: str) -> set[Path]:
    """Resolve a cache-key glob against a crate folder; `..` parts are walked first."""
    base = crate_dir
    parts = Path(pattern).parts
    while parts and parts[0] == "..":
        base = base.parent
        parts = parts[1:]
    return {path.resolve() for path in base.glob("/".join(parts)) if path.is_file()}


# AC: MP-05.5
def test_both_extensions_load_side_by_side() -> None:
    """Both native modules import in one process and are two different modules."""
    names = [importlib.import_module(f"{package}._native").__name__ for package in PACKAGES]
    assert len(set(names)) == 2


def test_a_failed_environment_is_a_runtime_error() -> None:
    """`EnvironmentFailed` is a `RuntimeError` and is exported by the package."""
    assert issubclass(motion_bridge.EnvironmentFailed, RuntimeError)


@pytest.mark.parametrize("crate", ["motion-bridge", "motion-bridge-standin"])
def test_every_rust_input_is_in_the_cache_keys(crate: str) -> None:
    """Every Rust source, manifest and the lock file is among the files uv watches."""
    crate_dir = ROOT / "crates" / crate
    pyproject = tomllib.loads((crate_dir / "pyproject.toml").read_text(encoding="utf-8"))
    keys = pyproject["tool"]["uv"]["cache-keys"]
    covered: set[Path] = set()
    for key in keys:
        covered |= _resolve(crate_dir, key["file"])
    inputs = {path.resolve() for path in (ROOT / "crates").glob("*/src/**/*.rs")}
    inputs |= {path.resolve() for path in (ROOT / "crates").glob("*/Cargo.toml")}
    inputs |= {(ROOT / "Cargo.toml").resolve(), (ROOT / "Cargo.lock").resolve()}
    assert inputs - covered == set()
