"""The training loop: segments of collecting and learning, started or resumed (spec §6.4).

Every segment of `checkpoint_every` iterations starts the same way, in a run that was never
interrupted too: PyTorch is seeded and all environments are reset with one number, which follows
from the run's seed and the iteration. So a checkpoint needs no random state.
"""

from __future__ import annotations

import contextlib
import dataclasses
import logging
import math
import time
from collections.abc import Iterator, Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np
import torch
from gymnasium.vector import VectorEnv

from motion_trainer import envs
from motion_trainer.config import Config, check_iterations, read
from motion_trainer.export import export_onnx
from motion_trainer.log import Iteration, RunLog
from motion_trainer.ppo import Learner, UpdateStats, resolve_device
from motion_trainer.run_folder import RunFolder, RunFolderError, Start, describe_start

log = logging.getLogger(__name__)


class TrainingProblem(RuntimeError):
    """Learning that went wrong; the message names the iteration."""


@dataclass(frozen=True)
class _Session:
    """What a run holds while it trains."""

    config: Config
    env: VectorEnv
    info: envs.EnvInfo
    learner: Learner


def segment_seed(seed: int, iteration: int) -> int:
    """The seed of the segment that starts after `iteration` finished iterations."""
    return int(np.random.SeedSequence([seed, iteration]).generate_state(1)[0])


def start(config_path: Path, runs: Path, command: str, repo: Path) -> RunFolder:
    """Train a new run in `runs/<name>`; a refused start leaves no folder.

    `command` and the commit of the git checkout `repo` are noted in `run.json`.
    """
    config_text, config = read(config_path)
    with _open_session(config) as session:
        entry = describe_start(0, config.train.iterations, command, repo)
        run = RunFolder.create(runs, config_text, config, entry)
        _train(run, session, entry)
    return run


def resume(run: Path, iterations: int | None, command: str, repo: Path) -> RunFolder:
    """Go on from the newest checkpoint of the folder `run`, up to `iterations` in all.

    Without `iterations`, the target is that of the newest start.
    """
    folder = RunFolder.open(run)
    config = folder.config()
    starts = folder.starts()
    if iterations is None:
        iterations = starts[-1].iterations
    if iterations < 1:
        raise RunFolderError(
            f"cannot train {run} up to iteration {iterations}: the target must be at least 1"
        )
    check_iterations(iterations, config.train.checkpoint_every)
    checkpoint = folder.newest_checkpoint()
    first = checkpoint.iteration if checkpoint else 0
    if iterations < first:
        raise RunFolderError(f"cannot train {run} up to iteration {iterations}: it is at {first}")
    if iterations == first:
        log.info("%s has its %d iterations: nothing to do", run, iterations)
        return folder
    with _open_session(config) as session:
        if checkpoint:
            checkpoint.check_environment(session.info)
            session.learner.load(checkpoint.state())
        entry = describe_start(first, iterations, command, repo)
        _warn_about_changes(starts[-1], entry)
        folder.add_start(entry)
        _train(folder, session, entry)
    return folder


@contextlib.contextmanager
def _open_session(config: Config) -> Iterator[_Session]:
    """Create and check everything a run needs, and close the environment at the end."""
    device = resolve_device(config.device)
    torch.set_num_threads(config.torch_threads)
    with contextlib.closing(envs.create(config.env)) as env:
        info = envs.inspect(env, config.env.num_envs)
        torch.manual_seed(config.seed)
        learner = Learner(
            config.ppo,
            config.network,
            num_envs=config.env.num_envs,
            steps_per_env=config.train.steps_per_env,
            observation_size=info.observation_size,
            action_size=info.action_size,
            device=device,
        )
        yield _Session(config, env, info, learner)


def _warn_about_changes(before: Start, now: Start) -> None:
    """Another commit or other versions may change the numbers, but do not stop a run."""
    if before.commit != now.commit:
        log.warning("the run goes on with commit %s, before it was %s", now.commit, before.commit)
    for name, version in now.versions.items():
        old = before.versions.get(name)
        if old != version:
            log.warning("the run goes on with %s %s, before it was %s", name, version, old)


def _train(run: RunFolder, session: _Session, entry: Start) -> None:
    """Run the segments of a start; each one ends with a checkpoint."""
    every = session.config.train.checkpoint_every
    with RunLog(run.path, entry.first_iteration) as run_log:
        for finished in range(entry.first_iteration, entry.iterations, every):
            _segment(session, run_log, finished)
            last = finished + every
            state = session.learner.state()
            _check_state(state, last)
            checkpoint = run.save_checkpoint(
                last,
                state,
                session.info,
                lambda path: export_onnx(
                    session.learner.policy(), session.info.observation_size, path
                ),
            )
            log.info("iteration %d of %d: saved %s", last, entry.iterations, checkpoint.path)


def _segment(session: _Session, run_log: RunLog, finished: int) -> None:
    """Seed, reset, then collect and learn `checkpoint_every` times."""
    train = session.config.train
    seed = segment_seed(session.config.seed, finished)
    torch.manual_seed(seed)
    observations = envs.reset(session.env, session.info, seed, finished + 1)
    episodes = _Episodes(session.env.num_envs)
    for iteration in range(finished + 1, finished + train.checkpoint_every + 1):
        began = time.perf_counter()
        observations, terms = _collect(session, episodes, observations, iteration)
        collected = time.perf_counter()
        stats = session.learner.update(observations)
        learned = time.perf_counter()
        _check_finite(stats, iteration)
        mean_return, mean_length = episodes.take_means()
        run_log.write(
            Iteration(
                iteration=iteration,
                env_steps=iteration * train.steps_per_env * session.env.num_envs,
                mean_return=mean_return,
                mean_length=mean_length,
                stats=stats,
                collect_seconds=collected - began,
                learn_seconds=learned - collected,
                reward_terms=terms,
            )
        )


def _collect(
    session: _Session, episodes: _Episodes, observations: np.ndarray, iteration: int
) -> tuple[np.ndarray, dict[str, float] | None]:
    """Play one rollout; return the observations after it and the mean of each reward term."""
    train = session.config.train
    names = session.info.reward_terms
    totals = np.zeros(len(names))
    for _ in range(train.steps_per_env):
        actions = session.learner.act(observations)
        step = envs.step(session.env, session.info, actions, iteration)
        session.learner.record(step, train.reward_scale)
        episodes.add(step)
        if step.reward_terms is not None:
            totals += step.reward_terms.mean(axis=0, dtype=np.float64)
        observations = step.observations
    if not names:
        return observations, None
    means = (totals / train.steps_per_env).tolist()
    return observations, dict(zip(names, means, strict=True))


def _check_finite(stats: UpdateStats, iteration: int) -> None:
    for name, value in dataclasses.asdict(stats).items():
        if not math.isfinite(value):
            raise TrainingProblem(f"{name} is not finite at iteration {iteration}: {value}")


def _check_state(state: Mapping[str, Any], iteration: int) -> None:
    """The losses come before the last optimiser step, so they do not show what it broke."""
    for name, tensor in _tensors(state):
        if not torch.isfinite(tensor).all():
            raise TrainingProblem(f"{name} is not finite after iteration {iteration}")


def _tensors(value: Any, name: str = "state") -> Iterator[tuple[str, torch.Tensor]]:
    """Every tensor in nested dicts with its path."""
    if isinstance(value, torch.Tensor):
        yield name, value
    elif isinstance(value, Mapping):
        for key, item in value.items():
            yield from _tensors(item, f"{name}.{key}")


class _Episodes:
    """Returns and lengths of the episodes of a segment, from the environment's own rewards."""

    def __init__(self, num_envs: int) -> None:
        self._returns = np.zeros(num_envs)
        self._lengths = np.zeros(num_envs, dtype=np.int64)
        self._ended: list[tuple[float, int]] = []

    def add(self, step: envs.Step) -> None:
        """Count a step; an episode that ends in it is kept and the next one starts at zero."""
        self._returns += step.rewards
        self._lengths += 1
        ended = zip(self._returns[step.done], self._lengths[step.done], strict=True)
        self._ended.extend((float(total), int(length)) for total, length in ended)
        self._returns[step.done] = 0.0
        self._lengths[step.done] = 0

    def take_means(self) -> tuple[float | None, float | None]:
        """Mean return and length of the episodes that ended since the last call, if any."""
        ended, self._ended = self._ended, []
        if not ended:
            return None, None
        returns, lengths = zip(*ended, strict=True)
        return sum(returns) / len(ended), sum(lengths) / len(ended)
