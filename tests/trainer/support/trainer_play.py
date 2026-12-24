"""Plays a stored policy in the toy task with ONNX Runtime (test code)."""

from __future__ import annotations

from pathlib import Path

import numpy as np
import onnxruntime
import trainer_toy


def mean_return(policy: Path, episodes: int, seed: int) -> float:
    """Mean undiscounted return of `episodes` pendulum episodes played with `policy.onnx`.

    One episode per environment; environment `i` starts from seed `seed + i`. The policy's output
    is the action, as in play.
    """
    session = onnxruntime.InferenceSession(str(policy), providers=["CPUExecutionProvider"])
    env = trainer_toy.make(episodes)
    try:
        observations, _ = env.reset(seed=[seed + index for index in range(episodes)])
        returns = np.zeros(episodes)
        running = np.ones(episodes, bool)
        while running.any():
            actions = session.run(["actions"], {"obs": observations.astype(np.float32)})[0]
            observations, rewards, terminated, truncated, _ = env.step(actions)
            returns += np.where(running, rewards, 0.0)
            running &= ~(terminated | truncated)
    finally:
        env.close()
    return float(returns.mean())
