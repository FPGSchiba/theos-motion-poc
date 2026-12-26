"""The TOML config of a run: frozen dataclasses, read and checked (spec §5.4).

Types come from the dataclass fields, so a new key is one new field plus, when it has a range, one
rule in `RULES`. Nothing has a hidden default except `device`.
"""

from __future__ import annotations

import dataclasses
import math
import re
import tomllib
import typing
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any

# The name of a run becomes a folder, so it follows the rule of a layout name.
NAME_PATTERN = re.compile(r"[a-z0-9_-]+")
# The devices of §5.2. Whether this machine has one is checked by `ppo.resolve_device`.
DEVICES = ("cpu", "cuda", "mps")
# The names rsl_rl knows, without "identity" (no activation) and "crelu" (which gives CELU there).
ACTIVATIONS = (
    "elu",
    "selu",
    "relu",
    "lrelu",
    "tanh",
    "sigmoid",
    "softplus",
    "gelu",
    "swish",
    "mish",
)


class ConfigError(ValueError):
    """A config that cannot be used; the message names the key."""


@dataclass(frozen=True)
class EnvConfig:
    """How to create the vector environment: `factory(num_envs=…, **args)`."""

    factory: str
    num_envs: int
    args: dict[str, Any]


@dataclass(frozen=True)
class TrainConfig:
    """Length and rhythm of the training."""

    iterations: int
    steps_per_env: int
    checkpoint_every: int
    reward_scale: float


@dataclass(frozen=True)
class PpoConfig:
    """Settings of the PPO update."""

    gamma: float
    lam: float
    clip: float
    epochs: int
    minibatches: int
    learning_rate: float
    desired_kl: float
    entropy_coef: float
    value_coef: float
    max_grad_norm: float


@dataclass(frozen=True)
class NetworkConfig:
    """Hidden layers and activation, the same for policy and critic."""

    hidden: tuple[int, ...]
    activation: str


@dataclass(frozen=True)
class CurriculumConfig:
    """The optional curriculum: `levels` of them, and the share of time-outs that passes one."""

    levels: int
    success: float


@dataclass(frozen=True)
class Config:
    """A whole run config."""

    name: str
    seed: int
    torch_threads: int
    env: EnvConfig
    train: TrainConfig
    ppo: PpoConfig
    network: NetworkConfig
    device: str = "cpu"
    curriculum: CurriculumConfig | None = None


def _positive(v: Any) -> bool:
    return math.isfinite(v) and v > 0


def _unit(v: Any) -> bool:
    return math.isfinite(v) and 0 <= v <= 1


MAX_SEED = 2**63 - 1


def _non_negative(v: Any) -> bool:
    return math.isfinite(v) and v >= 0


# path -> (check on a value of the right type, what a valid value is)
RULES: dict[str, tuple[Callable[[Any], bool], str]] = {
    "name": (lambda v: NAME_PATTERN.fullmatch(v) is not None, "only a-z, 0-9, '-' and '_'"),
    "seed": (
        lambda v: 0 <= v <= MAX_SEED,
        f"from 0 to {MAX_SEED} (2**63 - 1, the limit of PyTorch)",
    ),
    "torch_threads": (lambda v: v >= 1, "at least 1"),
    "device": (lambda v: v in DEVICES, f"one of {', '.join(DEVICES)}"),
    "env.factory": (lambda v: re.fullmatch(r"[^:\s]+:[^:\s]+", v) is not None, "'module:function'"),
    "env.num_envs": (lambda v: v >= 1, "at least 1"),
    "train.iterations": (lambda v: v >= 1, "at least 1"),
    "train.steps_per_env": (lambda v: v >= 1, "at least 1"),
    "train.checkpoint_every": (lambda v: v >= 1, "at least 1"),
    "train.reward_scale": (_positive, "a finite number above 0"),
    "ppo.gamma": (_unit, "a number from 0 to 1"),
    "ppo.lam": (_unit, "a number from 0 to 1"),
    "ppo.clip": (_positive, "a finite number above 0"),
    "ppo.epochs": (lambda v: v >= 1, "at least 1"),
    "ppo.minibatches": (lambda v: v >= 1, "at least 1"),
    "ppo.learning_rate": (_positive, "a finite number above 0"),
    "ppo.desired_kl": (_positive, "a finite number above 0"),
    "ppo.entropy_coef": (_non_negative, "a finite number, 0 or more"),
    "ppo.value_coef": (_non_negative, "a finite number, 0 or more"),
    "ppo.max_grad_norm": (_positive, "a finite number above 0"),
    "curriculum.levels": (lambda v: v >= 1, "at least 1"),
    "curriculum.success": (_unit, "a number from 0 to 1"),
    "network.hidden": (
        lambda v: len(v) >= 1 and all(n >= 1 for n in v),
        "1 or more sizes, each ≥ 1",
    ),
    "network.activation": (lambda v: v in ACTIVATIONS, f"one of {', '.join(ACTIVATIONS)}"),
}


def check_iterations(iterations: int, checkpoint_every: int) -> None:
    """Refuse `train.iterations` that is not a multiple of `train.checkpoint_every` (§6.4)."""
    if checkpoint_every < 1 or iterations % checkpoint_every != 0:
        raise ConfigError(
            f"train.iterations ({iterations}) must be a multiple of "
            f"train.checkpoint_every ({checkpoint_every})"
        )


def _is(value: Any, kind: Any) -> bool:
    """True when `value` has the declared type; a bool is never an int or a float."""
    if isinstance(value, bool):
        return kind is bool
    if kind is float:
        return isinstance(value, int | float)
    origin = typing.get_origin(kind)
    if origin is tuple:
        item = typing.get_args(kind)[0]
        return isinstance(value, list) and all(_is(v, item) for v in value)
    if origin is dict:
        return isinstance(value, dict)
    return isinstance(value, kind)


def _table_type(kind: Any) -> type | None:
    """The dataclass of a table key: `Table`, or `Table | None` for an optional table."""
    if dataclasses.is_dataclass(kind):
        return kind if isinstance(kind, type) else None
    options = [arg for arg in typing.get_args(kind) if dataclasses.is_dataclass(arg)]
    return options[0] if options else None


def _build(cls: type, data: Mapping[str, Any], prefix: str) -> Any:
    """Build dataclass `cls` from a TOML table, checking keys, types and ranges."""
    hints = typing.get_type_hints(cls)
    fields = {f.name: f for f in dataclasses.fields(cls)}

    def path(key: str) -> str:
        return f"{prefix}.{key}" if prefix else key

    for key in data:
        if key not in fields:
            raise ConfigError(f"unknown key {path(key)}")
    values: dict[str, Any] = {}
    for key, field in fields.items():
        kind = hints[key]
        if key not in data:
            if field.default is not dataclasses.MISSING:
                values[key] = field.default
                continue
            what = "table" if _table_type(kind) or typing.get_origin(kind) is dict else "key"
            raise ConfigError(f"missing {what} {path(key)}")
        value = data[key]
        table = _table_type(kind)
        if table is not None:
            if not isinstance(value, dict):
                raise ConfigError(f"{path(key)} must be a table")
            values[key] = _build(table, value, path(key))
            continue
        if not _is(value, kind):
            raise ConfigError(f"{path(key)} must be of type {_type_name(kind)}, got {value!r}")
        try:
            value = _convert(value, kind)
        except OverflowError as error:
            raise ConfigError(f"{path(key)} is too large for a number") from error
        check, expected = RULES.get(path(key), (None, ""))
        if check is not None and not check(value):
            raise ConfigError(f"{path(key)} must be {expected}, got {value!r}")
        values[key] = value
    return cls(**values)


def _convert(value: Any, kind: Any) -> Any:
    if kind is float:
        return float(value)
    if typing.get_origin(kind) is tuple:
        return tuple(value)
    if typing.get_origin(kind) is dict:
        return dict(value)
    return value


def _type_name(kind: Any) -> str:
    return {int: "an integer", float: "a number", str: "a string"}.get(kind, str(kind))


def parse(text: str) -> Config:
    """Parse and check config text; every problem is a `ConfigError` that names the key."""
    try:
        data = tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        raise ConfigError(f"invalid TOML: {error}") from error
    config: Config = _build(Config, data, "")
    check_iterations(config.train.iterations, config.train.checkpoint_every)
    if config.curriculum is not None:
        for key in ("level", "levels"):
            if key in config.env.args:
                raise ConfigError(
                    f"env.args.{key} is given by the trainer when there is a [curriculum] table"
                )
    batch = config.env.num_envs * config.train.steps_per_env
    if config.ppo.minibatches > batch:
        raise ConfigError(
            f"ppo.minibatches ({config.ppo.minibatches}) must be at most "
            f"env.num_envs * train.steps_per_env ({batch})"
        )
    return config


def read(path: Path) -> tuple[bytes, Config]:
    """Read the file at `path` once; return its bytes and the config in them.

    The text is UTF-8, with or without a byte order mark; the bytes are returned as they are.
    """
    try:
        content = path.read_bytes()
        text = content.decode("utf-8-sig")
    except (OSError, UnicodeDecodeError) as error:
        raise ConfigError(f"cannot read config {path}: {error}") from error
    return content, parse(text)


def load(path: Path) -> Config:
    """Read and parse the file at `path`."""
    return read(path)[1]
