"""The command `motion-train` (spec §5.5)."""

from __future__ import annotations

import argparse
import logging
import shlex
import sys
from collections.abc import Sequence
from pathlib import Path

from motion_trainer import loop
from motion_trainer.config import ConfigError
from motion_trainer.envs import EnvironmentProblem
from motion_trainer.run_folder import RunFolderError

PROGRAM = "motion-train"
RUNS = Path("runs")  # in the working folder
EXPECTED_ERRORS = (ConfigError, RunFolderError, EnvironmentProblem, loop.TrainingProblem, OSError)

log = logging.getLogger(__name__)


def main(argv: Sequence[str] | None = None) -> int:
    """Start or resume a run; return 0, or 2 after an error the user can act on.

    Wrong arguments leave with code 2 too, by argparse. Any other error is a bug and is raised.
    """
    arguments = list(sys.argv[1:] if argv is None else argv)
    options = _parse(arguments)
    logging.basicConfig(format="%(asctime)s %(levelname)s %(message)s")
    logging.getLogger("motion_trainer").setLevel(logging.INFO)  # the ONNX exporter is chatty
    command = shlex.join([PROGRAM, *arguments])
    repo = Path.cwd()
    try:
        if options.resume is None:
            loop.start(options.config, RUNS, command, repo)
        else:
            loop.resume(options.resume, options.iterations, command, repo)
    except EXPECTED_ERRORS as error:
        log.error("%s", " ".join(str(error).splitlines()))
        return 2
    return 0


def _parse(arguments: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog=PROGRAM, description="Train a policy with PPO.")
    parser.add_argument("config", nargs="?", type=Path, help="TOML config of a new run")
    parser.add_argument("--resume", type=Path, metavar="RUN", help="run folder to go on with")
    parser.add_argument(
        "--iterations", type=int, help="with --resume: train up to this many iterations in all"
    )
    options = parser.parse_args(arguments)
    if (options.config is None) == (options.resume is None):
        parser.error("give either a config or --resume")
    if options.iterations is not None and options.resume is None:
        parser.error("--iterations needs --resume")
    return options


if __name__ == "__main__":
    sys.exit(main())
