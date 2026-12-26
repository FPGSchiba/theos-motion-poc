"""The log of a run: one JSON line per iteration, and the same numbers in TensorBoard (spec §6.1).

Opening the log at an iteration drops everything after it, so a resumed run goes on where its
checkpoint was made (spec §6.4).
"""

from __future__ import annotations

import contextlib
import dataclasses
import json
import math
from dataclasses import dataclass
from pathlib import Path
from types import TracebackType
from typing import TYPE_CHECKING, Any, BinaryIO, Self

from torch.utils.tensorboard import SummaryWriter

from motion_trainer.run_folder import RunFolderError

if TYPE_CHECKING:  # `ppo` loads rsl_rl, which the log does not need
    from motion_trainer.ppo import UpdateStats

LOG = "log.jsonl"
TENSORBOARD = "tensorboard"


@dataclass(frozen=True)
class Iteration:
    """The numbers of one iteration; the means are over the episodes that ended in it."""

    iteration: int
    env_steps: int
    mean_return: float | None
    mean_length: float | None
    stats: UpdateStats
    collect_seconds: float
    learn_seconds: float
    reward_terms: dict[str, float] | None
    level: int | None = None  # only in a run with a curriculum


class RunLog:
    """Writes `log.jsonl` and `tensorboard/` of a run folder; use it in a `with` statement."""

    def __init__(self, folder: Path, first_iteration: int) -> None:
        """Open the log after `first_iteration` finished iterations and drop what is later."""
        with contextlib.ExitStack() as opened:
            self._file = opened.enter_context((folder / LOG).open("a+b"))
            _drop_after(self._file, first_iteration)
            self._tensorboard = opened.enter_context(
                SummaryWriter(str(folder / TENSORBOARD), purge_step=first_iteration + 1)
            )
            self._opened = opened.pop_all()

    def __enter__(self) -> Self:
        """Return the open log."""
        return self

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        """Close both files, also after an error."""
        self._opened.close()

    def write(self, entry: Iteration) -> None:
        """Append one iteration to both logs and flush them.

        A value that is not finite is a `ValueError`, and nothing is written.
        """
        line = _line(entry)
        scalars = _scalars(line)
        for name, value in scalars.items():
            if not math.isfinite(value):
                raise ValueError(f"{name} of iteration {entry.iteration} is not finite: {value}")
        text = json.dumps(line, ensure_ascii=False, allow_nan=False) + "\n"
        self._file.write(text.encode("utf-8"))
        self._file.flush()
        for name, value in scalars.items():
            self._tensorboard.add_scalar(name, value, entry.iteration)
        self._tensorboard.flush()


def _line(entry: Iteration) -> dict[str, Any]:
    """The JSON object of an iteration, with its keys in their order."""
    line = {
        "iteration": entry.iteration,
        "env_steps": entry.env_steps,
        "mean_return": entry.mean_return,
        "mean_length": entry.mean_length,
        **({} if entry.level is None else {"level": entry.level}),
        **dataclasses.asdict(entry.stats),
        "collect_seconds": entry.collect_seconds,
        "learn_seconds": entry.learn_seconds,
    }
    return line if entry.reward_terms is None else {**line, "reward_terms": entry.reward_terms}


def _scalars(line: dict[str, Any]) -> dict[str, float]:
    """The numbers of a line by their TensorBoard name; the iteration is the step there."""
    terms = line.get("reward_terms", {})
    return {
        **{
            name: value
            for name, value in line.items()
            if name not in ("iteration", "reward_terms") and value is not None
        },
        **{f"reward_terms/{name}": value for name, value in terms.items()},
    }


def _drop_after(file: BinaryIO, last: int) -> None:
    """Keep lines 1 to `last`, which must be whole and of these iterations; cut off the rest."""
    file.seek(0)
    for number in range(1, last + 1):
        line = file.readline()
        if not line.endswith(b"\n") or _iteration_of(line) != number:
            raise RunFolderError(f"{file.name}: line {number} is not that of iteration {number}")
    file.truncate(file.tell())


def _iteration_of(line: bytes) -> int | None:
    try:
        return json.loads(line.decode("utf-8"))["iteration"]
    except ValueError, KeyError, TypeError:
        return None
