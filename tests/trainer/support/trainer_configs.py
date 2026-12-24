"""Configs of the trainer's tests, made from `pendulum.toml`."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

PENDULUM = Path(__file__).with_name("pendulum.toml")
SMALL = {
    "num_envs": 2,
    "steps_per_env": 8,
    "iterations": 4,
    "checkpoint_every": 2,
    "epochs": 2,
    "minibatches": 2,
}


def small(config: Path, **changes: Any) -> Path:
    """Write a variant of `pendulum.toml` that runs in a moment to `config`; return `config`.

    `changes` replace values by key; every key name is on one line of the file only.
    """
    text = PENDULUM.read_text(encoding="utf-8")
    for key, value in {**SMALL, **changes}.items():
        line = f"{key} = {json.dumps(value)}"  # JSON's numbers, texts and lists are TOML too
        text, count = re.subn(rf"^{key} = .*$", lambda _, line=line: line, text, flags=re.M)
        assert count == 1, f"{key} must be on exactly one line"
    config.write_text(text, encoding="utf-8", newline="")
    return config
