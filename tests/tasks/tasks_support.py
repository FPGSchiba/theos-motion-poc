"""Settings of the standing task for the tests (the table of `configs/standing.toml`)."""

from __future__ import annotations

import tomllib
from pathlib import Path
from typing import Any

TINY = Path(__file__).with_name("tiny.toml")
TERMS = ("alive", "upright", "height", "still", "pose", "action_rate", "fall")


def tiny_settings() -> dict[str, Any]:
    """The `[env.args.settings]` table of `tiny.toml`."""
    config = tomllib.loads(TINY.read_text(encoding="utf-8"))
    settings: dict[str, Any] = config["env"]["args"]["settings"]
    return settings


IMITATION_TINY = Path(__file__).with_name("imitation-tiny.toml")


def imitation_settings() -> dict[str, Any]:
    """The `[env.args.settings]` table of `imitation-tiny.toml`, without a curriculum."""
    config = tomllib.loads(IMITATION_TINY.read_text(encoding="utf-8"))
    settings: dict[str, Any] = config["env"]["args"]["settings"]
    return settings


STRIKE_TINY = Path(__file__).with_name("strike-tiny.toml")


def strike_settings() -> dict[str, Any]:
    """The `[env.args.settings]` table of `strike-tiny.toml`, without a curriculum."""
    config = tomllib.loads(STRIKE_TINY.read_text(encoding="utf-8"))
    settings: dict[str, Any] = config["env"]["args"]["settings"]
    return settings
