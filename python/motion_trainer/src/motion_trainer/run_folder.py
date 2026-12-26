"""The run folder: config, `run.json` and checkpoints that are whole or absent (spec §6.1).

Text is compared and stored as UTF-8 bytes, so no system changes its line ends. No file stays open
after a call, because Windows does not rename a folder with an open file in it.
"""

from __future__ import annotations

import dataclasses
import importlib.metadata
import json
import logging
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
from motion_trainer.curriculum import Segment
from motion_trainer.envs import EnvInfo

CONFIG = "config.toml"
RUN = "run.json"
CHECKPOINTS = "checkpoints"
STATE = "state.pt"
POLICY = "policy.onnx"
LAYOUT = "layout.json"
PHYSICS = "physics.json"
CURRICULUM = "curriculum.json"
CHECKPOINT_NAME = re.compile(r"[0-9]{6,}")
UNFINISHED = ".tmp"
PACKAGES = {"torch": "torch", "rsl_rl": "rsl-rl-lib", "gymnasium": "gymnasium"}
RETRY_SECONDS = 5.0  # a virus scanner or an open Explorer window holds files for a moment
RETRY_PAUSE_SECONDS = 0.1

log = logging.getLogger(__name__)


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

    def curriculum(self) -> Segment:
        """How the segment that ended with this checkpoint went; a run with a curriculum has it."""
        path = self.path / CURRICULUM
        try:
            data = json.loads(path.read_bytes())
            if not isinstance(data, dict) or set(data) != _SEGMENT_KEYS:
                raise ValueError(f"it must be an object with exactly {sorted(_SEGMENT_KEYS)}")
            segment = Segment(**data)
            _check_segment(segment)
        except (OSError, ValueError, TypeError) as error:
            raise RunFolderError(f"cannot read {path}: {error}") from error
        return segment

    def check_environment(self, info: EnvInfo) -> None:
        """Refuse an environment with another layout or other physics settings."""
        for name, text in _environment_texts(info).items():
            path = self.path / name
            try:
                stored = path.read_bytes()
            except FileNotFoundError:
                stored = None
            except OSError as error:
                raise RunFolderError(f"cannot read {path}: {error}") from error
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


_SEGMENT_KEYS = {field.name for field in dataclasses.fields(Segment)}


def _check_segment(segment: Segment) -> None:
    """Refuse a `curriculum.json` with values of the wrong type or range."""
    ok = (
        _is_int(segment.level)
        and segment.level >= 1
        and _is_int(segment.episodes)
        and segment.episodes >= 0
        and isinstance(segment.passed, bool)
        and (
            segment.success is None
            or (isinstance(segment.success, int | float) and not isinstance(segment.success, bool))
        )
    )
    if not ok:
        raise ValueError(f"the values are not those of a segment: {segment}")


def _is_int(value: Any) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _environment_texts(info: EnvInfo) -> dict[str, str | None]:
    return {LAYOUT: info.layout_json, PHYSICS: info.physics_json}


@dataclass(frozen=True)
class RunFolder:
    """The folder of one run; make it with `create` or `open`."""

    path: Path

    @classmethod
    def create(cls, runs: Path, config_text: bytes, config: Config, start: Start) -> RunFolder:
        """Create `runs/<name>` with the config as given and a `run.json` with the first start.

        It is built as `<name>.tmp` and renamed, so an interrupted call leaves no run behind.
        """
        path = runs / config.name
        if path.exists():
            raise RunFolderError(f"{path} exists: resume it, or give the run another name")
        unfinished = _new_unfinished(path)
        (unfinished / CONFIG).write_bytes(config_text)
        cls(unfinished)._write_run(
            {
                "name": config.name,
                "seed": config.seed,
                "device": config.device,
                "starts": [dataclasses.asdict(start)],
            }
        )
        _replace(unfinished, path)
        return cls(path)

    @classmethod
    def open(cls, path: Path) -> RunFolder:
        """Open an existing run and remove checkpoints that were not finished.

        One that cannot be removed is a warning: it does not stand in the way of the run.
        """
        for name in (CONFIG, RUN):
            if not (path / name).is_file():
                raise RunFolderError(f"{path} is not a run folder: it has no {name}")
        for unfinished in (path / CHECKPOINTS).glob(f"*{UNFINISHED}"):
            if not unfinished.is_dir():
                continue
            try:
                _remove(unfinished)
            except OSError as error:
                log.warning("cannot remove the unfinished checkpoint %s: %s", unfinished, error)
        return cls(path)

    def config(self) -> Config:
        """The config the run was created with."""
        return load(self.path / CONFIG)

    def starts(self) -> list[Start]:
        """Every start so far, the oldest first; there is at least one."""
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
        curriculum: Segment | None = None,
    ) -> Checkpoint:
        """Write a checkpoint beside its final place, then rename it.

        `write_policy` gets the path of the `policy.onnx` to write. A `curriculum` is written as
        `curriculum.json`.
        """
        path = self.path / CHECKPOINTS / f"{iteration:06d}"
        if path.exists():
            raise RunFolderError(f"checkpoint {path} exists")
        unfinished = _new_unfinished(path)
        torch.save({"iteration": iteration, "learner": state}, unfinished / STATE)
        write_policy(unfinished / POLICY)
        for name, text in _environment_texts(info).items():
            if text is not None:
                (unfinished / name).write_bytes(text.encode("utf-8"))
        if curriculum is not None:
            text = json.dumps(dataclasses.asdict(curriculum), indent=2) + "\n"
            (unfinished / CURRICULUM).write_bytes(text.encode("utf-8"))
        _replace(unfinished, path)
        return Checkpoint(path, iteration)

    def _read_run(self) -> tuple[dict[str, Any], list[Start]]:
        path = self.path / RUN
        try:
            data = json.loads(path.read_bytes())
            starts = [Start(**entry) for entry in data["starts"]]
            if not starts:
                raise ValueError("it has no starts")
            return data, starts
        except (OSError, ValueError, KeyError, TypeError) as error:
            raise RunFolderError(f"cannot read {path}: {error!r}") from error

    def _write_run(self, data: dict[str, Any]) -> None:
        path = self.path / RUN
        unfinished = path.with_name(path.name + UNFINISHED)
        text = json.dumps(data, indent=2, ensure_ascii=False) + "\n"
        unfinished.write_bytes(text.encode("utf-8"))
        _replace(unfinished, path)


def _new_unfinished(path: Path) -> Path:
    """An empty folder beside `path`, to be renamed to it; a leftover one is removed first."""
    unfinished = path.with_name(path.name + UNFINISHED)
    if unfinished.is_dir():
        _remove(unfinished)
    unfinished.mkdir(parents=True)
    return unfinished


def _replace(source: Path, target: Path) -> None:
    _try_again(lambda: os.replace(source, target))


def _remove(folder: Path) -> None:
    _try_again(lambda: shutil.rmtree(folder))


def _try_again(action: Callable[[], None]) -> None:
    """Do `action`, and again for a while when another program holds a file on Windows."""
    deadline = time.monotonic() + RETRY_SECONDS
    while True:
        try:
            action()
            return
        except PermissionError:
            if time.monotonic() >= deadline:
                raise
        time.sleep(RETRY_PAUSE_SECONDS)
