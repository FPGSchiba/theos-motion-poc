"""The run folder: config, `run.json` and checkpoints that are whole or absent (spec §6.1).

Text is compared and stored as UTF-8 bytes, so no system changes its line ends. No file stays open
after a call, because Windows does not rename a folder with an open file in it.
"""

from __future__ import annotations

import dataclasses
import importlib.metadata
import json
import os
import pickle
import platform
import re
import shutil
import subprocess
import time
from collections.abc import Callable
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import torch

from motion_trainer.config import Config, load
from motion_trainer.envs import EnvInfo

CONFIG = "config.toml"
RUN = "run.json"
CHECKPOINTS = "checkpoints"
STATE = "state.pt"
POLICY = "policy.onnx"
LAYOUT = "layout.json"
PHYSICS = "physics.json"
CHECKPOINT_NAME = re.compile(r"[0-9]{6,}")
UNFINISHED = ".tmp"
PACKAGES = {"torch": "torch", "rsl_rl": "rsl-rl-lib", "gymnasium": "gymnasium"}
RENAME_SECONDS = 5.0  # a virus scanner or an open Explorer window holds files for a moment
RENAME_PAUSE_SECONDS = 0.1


class RunFolderError(RuntimeError):
    """A run folder that cannot be created, read or continued."""


@dataclass(frozen=True)
class Start:
    """One start of a run: when, how far, and what it ran with."""

    time: str
    first_iteration: int
    iterations: int
    command: str
    commit: str
    dirty: bool
    versions: dict[str, str]


def describe_start(first_iteration: int, iterations: int, command: str, repo: Path) -> Start:
    """Describe a start that happens now, with the commit of the git checkout `repo`.

    `dirty` tells whether tracked files had changes.
    """
    versions = {name: importlib.metadata.version(package) for name, package in PACKAGES.items()}
    return Start(
        time=datetime.now(UTC).isoformat(timespec="seconds"),
        first_iteration=first_iteration,
        iterations=iterations,
        command=command,
        commit=_git(repo, "rev-parse", "--verify", "HEAD"),
        dirty=_git(repo, "status", "--porcelain", "--untracked-files=no") != "",
        versions={"python": platform.python_version(), **versions},
    )


def _git(repo: Path, *args: str) -> str:
    # No optional locks: a start must not disturb a git command that runs at the same time.
    command = ["git", "--no-optional-locks", "-C", str(repo), *args]
    try:
        done = subprocess.run(
            command, check=True, capture_output=True, encoding="utf-8", errors="replace"
        )
    except OSError as error:
        raise RunFolderError(f"cannot read the commit of {repo}: {error}") from error
    except subprocess.CalledProcessError as error:
        raise RunFolderError(f"cannot read the commit of {repo}: {error.stderr.strip()}") from error
    return done.stdout.strip()


@dataclass(frozen=True)
class Checkpoint:
    """A complete checkpoint folder."""

    path: Path
    iteration: int

    def state(self) -> dict[str, Any]:
        """The learner's state, on the CPU whatever device it was saved from."""
        path = self.path / STATE
        try:
            stored = torch.load(path, map_location="cpu", weights_only=True)
            iteration, learner = stored["iteration"], stored["learner"]
        except (
            OSError,
            EOFError,
            RuntimeError,
            pickle.UnpicklingError,
            KeyError,
            TypeError,
        ) as error:
            raise RunFolderError(f"cannot read {path}: {error}") from error
        if iteration != self.iteration:
            raise RunFolderError(f"{path} is of iteration {iteration}, not {self.iteration}")
        return learner

    def check_environment(self, info: EnvInfo) -> None:
        """Refuse an environment with another layout or other physics settings."""
        for name, text in _environment_texts(info).items():
            path = self.path / name
            stored = path.read_bytes() if path.exists() else None
            given = None if text is None else text.encode("utf-8")
            if stored == given:
                continue
            if stored is None:
                problem = "is missing, but the environment has one"
            elif given is None:
                problem = "exists, but the environment has none"
            else:
                problem = "differs from that of the environment"
            raise RunFolderError(f"{path} {problem}")


def _environment_texts(info: EnvInfo) -> dict[str, str | None]:
    return {LAYOUT: info.layout_json, PHYSICS: info.physics_json}


@dataclass(frozen=True)
class RunFolder:
    """The folder of one run; make it with `create` or `open`."""

    path: Path

    @classmethod
    def create(cls, runs: Path, config_text: bytes, config: Config) -> RunFolder:
        """Create `runs/<name>` with the config as given and a `run.json` without starts."""
        path = runs / config.name
        runs.mkdir(parents=True, exist_ok=True)
        try:
            path.mkdir()
        except FileExistsError as error:
            raise RunFolderError(
                f"{path} exists: resume it, or give the run another name"
            ) from error
        (path / CONFIG).write_bytes(config_text)
        run = cls(path)
        run._write_run(
            {"name": config.name, "seed": config.seed, "device": config.device, "starts": []}
        )
        return run

    @classmethod
    def open(cls, path: Path) -> RunFolder:
        """Open an existing run and remove checkpoints that were not finished."""
        for name in (CONFIG, RUN):
            if not (path / name).is_file():
                raise RunFolderError(f"{path} is not a run folder: it has no {name}")
        for unfinished in (path / CHECKPOINTS).glob(f"*{UNFINISHED}"):
            shutil.rmtree(unfinished)
        return cls(path)

    def config(self) -> Config:
        """The config the run was created with."""
        return load(self.path / CONFIG)

    def starts(self) -> list[Start]:
        """Every start so far, the oldest first."""
        return self._read_run()[1]

    def add_start(self, start: Start) -> None:
        """Append a start to `run.json`."""
        data, starts = self._read_run()
        entries = [dataclasses.asdict(entry) for entry in (*starts, start)]
        self._write_run({**data, "starts": entries})

    def newest_checkpoint(self) -> Checkpoint | None:
        """The finished checkpoint with the highest iteration, or `None`."""
        checkpoints = [
            Checkpoint(path, int(path.name))
            for path in (self.path / CHECKPOINTS).glob("*")
            if CHECKPOINT_NAME.fullmatch(path.name)
        ]
        return max(checkpoints, key=lambda checkpoint: checkpoint.iteration, default=None)

    def save_checkpoint(
        self,
        iteration: int,
        state: dict[str, Any],
        info: EnvInfo,
        write_policy: Callable[[Path], None],
    ) -> Checkpoint:
        """Write a checkpoint beside its final place, then rename it.

        `write_policy` gets the path of the `policy.onnx` to write.
        """
        path = self.path / CHECKPOINTS / f"{iteration:06d}"
        if path.exists():
            raise RunFolderError(f"checkpoint {path} exists")
        unfinished = path.with_name(path.name + UNFINISHED)
        if unfinished.exists():
            shutil.rmtree(unfinished)
        unfinished.mkdir(parents=True)
        torch.save({"iteration": iteration, "learner": state}, unfinished / STATE)
        write_policy(unfinished / POLICY)
        for name, text in _environment_texts(info).items():
            if text is not None:
                (unfinished / name).write_bytes(text.encode("utf-8"))
        _replace(unfinished, path)
        return Checkpoint(path, iteration)

    def _read_run(self) -> tuple[dict[str, Any], list[Start]]:
        path = self.path / RUN
        try:
            data = json.loads(path.read_bytes())
            return data, [Start(**entry) for entry in data["starts"]]
        except (OSError, ValueError, KeyError, TypeError) as error:
            raise RunFolderError(f"cannot read {path}: {error!r}") from error

    def _write_run(self, data: dict[str, Any]) -> None:
        path = self.path / RUN
        unfinished = path.with_name(path.name + UNFINISHED)
        text = json.dumps(data, indent=2, ensure_ascii=False) + "\n"
        unfinished.write_bytes(text.encode("utf-8"))
        _replace(unfinished, path)


def _replace(source: Path, target: Path) -> None:
    """Rename, and try again for a while when another program holds a file on Windows."""
    deadline = time.monotonic() + RENAME_SECONDS
    while True:
        try:
            os.replace(source, target)
            return
        except PermissionError:
            if time.monotonic() >= deadline:
                raise
        time.sleep(RENAME_PAUSE_SECONDS)
