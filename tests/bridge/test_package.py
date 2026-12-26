"""The packages of the bridge: both extensions load, and uv knows every Rust input."""

from __future__ import annotations

import importlib
import os
import subprocess
import time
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


# What a crate's build reads, relative to the folder of the crate (the Rust sources of a neighbour
# are deep and flat on purpose).
INPUTS = [
    "pyproject.toml",
    "src/own.rs",
    "build.rs",
    "Cargo.toml",
    "../dep/src/lib.rs",
    "../dep/src/sub/deep.rs",
    "../dep/build.rs",
    "../dep/Cargo.toml",
    "../../Cargo.toml",
    "../../Cargo.lock",
    "../../.cargo/config.toml",
    "../../rust-toolchain.toml",
]


def _uv_sync(project: Path, *args: str) -> str:
    """Run `uv sync` in a project of its own, away from the environment of this test run."""
    # No inherited UV_* setting (UV_PROJECT_ENVIRONMENT could point into the repository), except
    # the cache folder, so that the cases do not download the build backend again and again.
    env = {
        name: value
        for name, value in os.environ.items()
        if name != "VIRTUAL_ENV" and (not name.startswith("UV_") or name == "UV_CACHE_DIR")
    }
    done = subprocess.run(
        ["uv", "sync", *args], cwd=project, env=env, check=True, capture_output=True, text=True
    )
    return done.stdout + done.stderr


@pytest.fixture
def throwaway(tmp_path: Path, request: pytest.FixtureRequest) -> Path:
    """A package below `crates/` with the real cache keys of `request.param`, and its neighbours.

    The build backend is setuptools, which needs no Rust; only uv's judgement of "changed" counts.
    """
    crate: str = request.param
    pyproject = tomllib.loads((ROOT / "crates" / crate / "pyproject.toml").read_text("utf-8"))
    keys = pyproject["tool"]["uv"]["cache-keys"]
    app = tmp_path / "crates" / "app"
    (app / "app").mkdir(parents=True)
    (app / "app" / "__init__.py").write_text("", encoding="utf-8")
    for name in INPUTS:
        path = app / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("x", encoding="utf-8")
    cache_keys = ", ".join('{ file = "' + key["file"] + '" }' for key in keys)
    (app / "pyproject.toml").write_text(
        '[project]\nname = "app"\nversion = "0.1.0"\nrequires-python = ">=3.14"\n'
        '[build-system]\nrequires = ["setuptools"]\nbuild-backend = "setuptools.build_meta"\n'
        '[tool.setuptools]\npackages = ["app"]\n'
        f"[tool.uv]\ncache-keys = [{cache_keys}]\n",
        encoding="utf-8",
    )
    _uv_sync(app, "--quiet")
    return app


@pytest.mark.parametrize("throwaway", ["motion-bridge", "motion-bridge-standin"], indirect=True)
def test_uv_leaves_an_unchanged_package_alone(throwaway: Path) -> None:
    """Asked by uv itself: with no change there is nothing to do."""
    assert "Would make no changes" in _uv_sync(throwaway, "--dry-run")


@pytest.mark.parametrize("throwaway", ["motion-bridge", "motion-bridge-standin"], indirect=True)
def test_every_cache_key_has_an_input_here(throwaway: Path) -> None:
    """A new key in a crate's list needs an input in `INPUTS`, or its test would never run."""
    keys = tomllib.loads((throwaway / "pyproject.toml").read_text("utf-8"))["tool"]["uv"][
        "cache-keys"
    ]
    for key in keys:
        assert _resolve(throwaway, key["file"]), f"no input of INPUTS is watched by {key['file']}"


@pytest.mark.parametrize("input_file", INPUTS)
@pytest.mark.parametrize("throwaway", ["motion-bridge", "motion-bridge-standin"], indirect=True)
def test_uv_rebuilds_when_a_rust_input_changes(throwaway: Path, input_file: str) -> None:
    """A newer Rust source, manifest, lock or toolchain file makes uv install the package again."""
    later = time.time() + 3600
    os.utime(throwaway / input_file, (later, later))
    assert "Would install 1 package" in _uv_sync(throwaway, "--dry-run")
