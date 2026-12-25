"""Bench: steps per second of the stand-in batch for 1 up to all threads, written as results.

Run: `uv run python tests/bridge/bench.py --out <file>.json`. The numbers come from this run and
are never typed by hand.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

import motion_bridge_standin
import numpy as np
from motion_bridge_standin import _native

# Iterations of the stand-in's loop per step: about 0.1 ms of work for one environment (about 6 ns
# an iteration), as measured on an Apple M1 Pro with the release build that uv makes, so that the
# time of a step is work and not the calls around it.
WORK = 17_500
SEED = 0
WARMUP_STEPS = 10
TASK = "standin"
REPO = Path(__file__).resolve().parents[2]


def thread_counts(max_threads: int | None) -> list[int]:
    """Return 1 up to `max_threads`, or up to the threads of a default batch."""
    if max_threads is None:
        env = motion_bridge_standin.make(TASK, 1)
        try:
            max_threads = env.threads
        finally:
            env.close()
    return list(range(1, max_threads + 1))


def steps_per_second(num_envs: int, steps: int, threads: int) -> tuple[int, float]:
    """Return the threads of the pool and the environment steps per second it made.

    One step of the batch is `num_envs` environment steps. The first `WARMUP_STEPS` are not timed.
    """
    env = motion_bridge_standin.make(TASK, num_envs, json.dumps({"work": WORK}), threads)
    try:
        env.reset(seed=SEED)
        actions = np.zeros((num_envs, env.single_action_space.shape[0]), dtype=np.float32)
        for _ in range(WARMUP_STEPS):
            env.step(actions)
        started = time.perf_counter()
        for _ in range(steps):
            env.step(actions)
        elapsed = time.perf_counter() - started
        return env.threads, num_envs * steps / elapsed
    finally:
        env.close()


def whole_number_from_one(text: str) -> int:
    """Return `text` as a whole number from 1; an argparse `type=` function."""
    try:
        number = int(text)
    except ValueError:
        raise argparse.ArgumentTypeError(f"expected a whole number from 1, got {text!r}") from None
    if number < 1:
        raise argparse.ArgumentTypeError(f"expected a whole number from 1, got {number}")
    return number


def parse(argv: list[str] | None) -> argparse.Namespace:
    """Read the command line."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, required=True, help="the results file to write")
    parser.add_argument(
        "--num-envs", type=whole_number_from_one, default=1024, help="environments in the batch"
    )
    parser.add_argument(
        "--steps", type=whole_number_from_one, default=200, help="timed steps of the batch"
    )
    parser.add_argument(
        "--max-threads", type=whole_number_from_one, default=None, help="default: all of them"
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> None:
    """Bench 1 up to all threads and write the results file."""
    options = parse(argv)
    # The command line is what the process was started with; a caller that gives `argv` gets it
    # behind the name of this file.
    args = list(sys.orig_argv) if argv is None else ["python", Path(__file__).name, *argv]
    measured = [
        steps_per_second(options.num_envs, options.steps, threads)
        for threads in thread_counts(options.max_threads)
    ]
    _native.write_bench(str(options.out), args, str(REPO), SEED, options.num_envs, measured)


if __name__ == "__main__":
    main()
