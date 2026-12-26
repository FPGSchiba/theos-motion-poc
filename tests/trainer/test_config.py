"""Tests of the TOML config of the trainer (§5.4 of the P06 spec)."""

from __future__ import annotations

import dataclasses
import re
import typing
from pathlib import Path

import pytest
from motion_trainer.config import (
    RULES,
    Config,
    ConfigError,
    CurriculumConfig,
    check_iterations,
    load,
    parse,
    read,
)

# The settings of the smoke test (spec §8). Every key name is unique in the text, and tables are
# separated by a blank line: the helpers below rely on both.
VALID = """\
name = "pendulum"
seed = 7
torch_threads = 1

[env]
factory = "toy_pendulum:make_env"
num_envs = 16

[env.args]
gravity = 10.0

[train]
iterations = 100
steps_per_env = 128
checkpoint_every = 20
reward_scale = 0.1

[ppo]
gamma = 0.9
lam = 0.95
clip = 0.2
epochs = 10
minibatches = 8
learning_rate = 1e-3
desired_kl = 0.01
entropy_coef = 0.0
value_coef = 1.0
max_grad_norm = 1.0

[network]
hidden = [64, 64]
activation = "elu"
"""

TABLES = ("env", "env.args", "train", "ppo", "network")
KEYS = {
    "": ("name", "seed", "torch_threads"),
    "env": ("factory", "num_envs"),
    "train": ("iterations", "steps_per_env", "checkpoint_every", "reward_scale"),
    "ppo": (
        "gamma",
        "lam",
        "clip",
        "epochs",
        "minibatches",
        "learning_rate",
        "desired_kl",
        "entropy_coef",
        "value_coef",
        "max_grad_norm",
    ),
    "network": ("hidden", "activation"),
}
PATHS = [f"{table}.{key}".lstrip(".") for table, keys in KEYS.items() for key in keys]


def with_line(text: str, key: str, new: str) -> str:
    """Return `text` with the line of `key` replaced by `new` (a line, or "" to drop it)."""
    lines = text.splitlines()
    hits = [i for i, line in enumerate(lines) if re.match(rf"{re.escape(key)}\s*=", line)]
    assert len(hits) == 1, f"{key} must be on exactly one line"
    lines[hits[0] : hits[0] + 1] = [new] if new else []
    return "\n".join(lines) + "\n"


def without_table(text: str, table: str) -> str:
    """Return `text` without the blocks of `[table]` and of its own tables."""
    blocks = text.split("\n\n")
    kept = [b for b in blocks if not b.startswith((f"[{table}]\n", f"[{table}."))]
    assert len(kept) < len(blocks), f"{table} must be a block"
    return "\n\n".join(kept)


def with_extra_key(text: str, table: str) -> str:
    """Return `text` with an unknown key in `table` ("" is the top level)."""
    if not table:
        return "bogus = 1\n" + text
    return text.replace(f"[{table}]\n", f"[{table}]\nbogus = 1\n", 1)


# AC: MP-06.1
def test_a_valid_config_parses() -> None:
    config = parse(VALID)
    assert isinstance(config, Config)
    assert (config.name, config.seed, config.torch_threads) == ("pendulum", 7, 1)
    assert config.device == "cpu"
    assert config.env.factory == "toy_pendulum:make_env"
    assert config.env.num_envs == 16
    assert config.env.args == {"gravity": 10.0}
    assert (config.train.iterations, config.train.steps_per_env) == (100, 128)
    assert (config.train.checkpoint_every, config.train.reward_scale) == (20, 0.1)
    ppo = config.ppo
    assert (ppo.gamma, ppo.lam, ppo.clip) == (0.9, 0.95, 0.2)
    assert (ppo.epochs, ppo.minibatches) == (10, 8)
    assert (ppo.learning_rate, ppo.desired_kl) == (1e-3, 0.01)
    assert (ppo.entropy_coef, ppo.value_coef, ppo.max_grad_norm) == (0.0, 1.0, 1.0)
    assert config.network.hidden == (64, 64)
    assert config.network.activation == "elu"


def test_a_device_can_be_given() -> None:
    assert parse('device = "mps"\n' + VALID).device == "mps"


def test_load_reads_a_file(tmp_path: Path) -> None:
    path = tmp_path / "config.toml"
    path.write_text(VALID, encoding="utf-8", newline="")
    assert load(path) == parse(VALID)


def test_a_byte_order_mark_is_ignored_and_kept(tmp_path: Path) -> None:
    # Windows PowerShell 5 writes UTF-8 files with a byte order mark.
    path = tmp_path / "config.toml"
    raw = b"\xef\xbb\xbf" + VALID.encode("utf-8")
    path.write_bytes(raw)
    content, config = read(path)
    assert content == raw
    assert config == parse(VALID)
    assert load(path) == parse(VALID)


def test_a_missing_file_is_a_config_error(tmp_path: Path) -> None:
    with pytest.raises(ConfigError, match=r"nope\.toml"):
        load(tmp_path / "nope.toml")


@pytest.mark.parametrize("path", PATHS)
def test_every_missing_key_is_named(path: str) -> None:
    key = path.rpartition(".")[2]
    with pytest.raises(ConfigError, match=re.escape(path)):
        parse(with_line(VALID, key, ""))


@pytest.mark.parametrize("table", TABLES)
def test_every_missing_table_is_named(table: str) -> None:
    with pytest.raises(ConfigError, match=rf"^missing table {re.escape(table)}$"):
        parse(without_table(VALID, table))


def field_paths(cls: type, prefix: str = "") -> set[str]:
    """The path of every value in the config dataclass `cls`, for example `ppo.gamma`."""
    paths: set[str] = set()
    for key, kind in typing.get_type_hints(cls).items():
        kind = next((a for a in typing.get_args(kind) if dataclasses.is_dataclass(a)), kind)
        nested = dataclasses.is_dataclass(kind)
        paths |= field_paths(kind, f"{prefix}{key}.") if nested else {prefix + key}
    return paths


def test_every_field_has_a_rule_and_every_rule_a_field() -> None:
    # `env.args` needs no rule: any table is valid, only the factory knows its keys.
    assert field_paths(Config) - {"env.args"} == set(RULES)


@pytest.mark.parametrize("table", ["", "env", "train", "ppo", "network"])
def test_an_unknown_key_is_named(table: str) -> None:
    expected = f"{table}.bogus".lstrip(".")
    with pytest.raises(ConfigError, match=re.escape(expected)):
        parse(with_extra_key(VALID, table))


def test_env_args_takes_any_key() -> None:
    config = parse(with_extra_key(VALID, "env.args"))
    assert config.env.args["bogus"] == 1


@pytest.mark.parametrize(
    ("key", "line", "path"),
    [
        ("seed", "seed = true", "seed"),
        ("num_envs", 'num_envs = "8"', "env.num_envs"),
        ("epochs", "epochs = 1.5", "ppo.epochs"),
        ("hidden", 'hidden = "64"', "network.hidden"),
        ("hidden", 'hidden = ["a"]', "network.hidden"),
        ("hidden", "hidden = [true]", "network.hidden"),
        ("gamma", 'gamma = "0.9"', "ppo.gamma"),
        ("gamma", "gamma = true", "ppo.gamma"),
        ("name", "name = 3", "name"),
        ("factory", "factory = 3", "env.factory"),
        ("activation", "activation = 3", "network.activation"),
    ],
)
def test_a_wrong_type_is_named(key: str, line: str, path: str) -> None:
    with pytest.raises(ConfigError, match=re.escape(path)):
        parse(with_line(VALID, key, line))


def test_a_table_of_the_wrong_type_is_named() -> None:
    with pytest.raises(ConfigError, match="ppo"):
        parse("ppo = 3\n" + without_table(VALID, "ppo"))
    without_args = without_table(VALID, "env.args")
    with pytest.raises(ConfigError, match=r"env\.args must be .*got 3"):
        parse(with_line(without_args, "num_envs", "num_envs = 16\nargs = 3"))


def test_an_integer_beyond_the_range_of_a_float_is_named() -> None:
    with pytest.raises(ConfigError, match=r"train\.reward_scale"):
        parse(with_line(VALID, "reward_scale", f"reward_scale = 1{'0' * 400}"))


def test_an_int_for_a_float_becomes_a_float() -> None:
    config = parse(with_line(VALID, "max_grad_norm", "max_grad_norm = 2"))
    assert config.ppo.max_grad_norm == 2.0
    assert isinstance(config.ppo.max_grad_norm, float)


@pytest.mark.parametrize(
    ("key", "line", "path"),
    [
        ("name", 'name = "../x"', "name"),
        ("name", 'name = "A"', "name"),
        ("name", 'name = ""', "name"),
        ("seed", "seed = -1", "seed"),
        ("seed", f"seed = {2**63}", "seed"),
        ("torch_threads", "torch_threads = 0", "torch_threads"),
        ("seed", 'seed = 1\ndevice = "gpu"', "device"),
        ("factory", 'factory = "toy_pendulum"', "env.factory"),
        ("num_envs", "num_envs = 0", "env.num_envs"),
        ("iterations", "iterations = 0", "train.iterations"),
        ("steps_per_env", "steps_per_env = 0", "train.steps_per_env"),
        ("checkpoint_every", "checkpoint_every = 0", "train.checkpoint_every"),
        ("reward_scale", "reward_scale = 0", "train.reward_scale"),
        ("reward_scale", "reward_scale = nan", "train.reward_scale"),
        ("reward_scale", "reward_scale = inf", "train.reward_scale"),
        ("gamma", "gamma = 1.1", "ppo.gamma"),
        ("lam", "lam = -0.1", "ppo.lam"),
        ("clip", "clip = 0", "ppo.clip"),
        ("epochs", "epochs = 0", "ppo.epochs"),
        ("minibatches", "minibatches = 0", "ppo.minibatches"),
        ("minibatches", "minibatches = 2049", "ppo.minibatches"),  # 16 * 128 = 2048
        ("learning_rate", "learning_rate = 0", "ppo.learning_rate"),
        ("desired_kl", "desired_kl = 0", "ppo.desired_kl"),
        ("entropy_coef", "entropy_coef = -1", "ppo.entropy_coef"),
        ("value_coef", "value_coef = -1", "ppo.value_coef"),
        ("max_grad_norm", "max_grad_norm = 0", "ppo.max_grad_norm"),
        ("hidden", "hidden = []", "network.hidden"),
        ("hidden", "hidden = [64, 0]", "network.hidden"),
        ("activation", 'activation = "foo"', "network.activation"),
    ],
)
def test_a_value_out_of_range_is_named(key: str, line: str, path: str) -> None:
    with pytest.raises(ConfigError, match=re.escape(path)):
        parse(with_line(VALID, key, line))


def test_the_largest_minibatch_count_is_valid() -> None:
    assert parse(with_line(VALID, "minibatches", "minibatches = 2048")).ppo.minibatches == 2048


def test_the_device_is_checked_in_a_file_without_other_changes() -> None:
    with pytest.raises(ConfigError, match="device"):
        parse('device = "tpu"\n' + VALID)


# AC: MP-06.4
def test_iterations_must_be_a_multiple_of_checkpoint_every() -> None:
    check_iterations(100, 20)
    with pytest.raises(ConfigError, match=r"(?s)(?=.*100)(?=.*30)(?=.*iterations)(?=.*checkpoint)"):
        check_iterations(100, 30)


def test_parse_applies_the_iteration_rule() -> None:
    text = with_line(VALID, "checkpoint_every", "checkpoint_every = 30")
    with pytest.raises(ConfigError, match="checkpoint_every"):
        parse(text)


def test_broken_toml_is_a_config_error() -> None:
    with pytest.raises(ConfigError, match="TOML"):
        parse("name = ")


def test_a_file_that_is_not_utf_8_is_a_config_error(tmp_path: Path) -> None:
    path = tmp_path / "utf16.toml"
    path.write_text(VALID, encoding="utf-16")  # as PowerShell's `>` writes it
    with pytest.raises(ConfigError, match=r"utf16\.toml"):
        load(path)


CURRICULUM = "\n[curriculum]\nlevels = 12\nsuccess = 0.9\n"


# AC: MP-10.2
def test_the_curriculum_table_is_optional() -> None:
    assert parse(VALID).curriculum is None
    assert parse(VALID + CURRICULUM).curriculum == CurriculumConfig(levels=12, success=0.9)


@pytest.mark.parametrize(
    ("line", "path"),
    [
        ("levels = 0", "curriculum.levels"),
        ("levels = 1.5", "curriculum.levels"),
        ("success = 1.1", "curriculum.success"),
        ("success = -0.1", "curriculum.success"),
        ("success = true", "curriculum.success"),
    ],
)
# AC: MP-10.2
def test_a_wrong_curriculum_value_is_named(line: str, path: str) -> None:
    key = line.partition(" ")[0]
    text = VALID + with_line(CURRICULUM, key, line)
    with pytest.raises(ConfigError, match=re.escape(path)):
        parse(text)


# AC: MP-10.2
def test_an_unknown_curriculum_key_is_named() -> None:
    with pytest.raises(ConfigError, match=r"curriculum\.levls"):
        parse(VALID + CURRICULUM + "levls = 3\n")


# AC: MP-10.2
def test_a_missing_curriculum_key_is_named() -> None:
    with pytest.raises(ConfigError, match=r"missing key curriculum\.success"):
        parse(VALID + "\n[curriculum]\nlevels = 3\n")


@pytest.mark.parametrize("key", ["level", "levels"])
# AC: MP-10.2
def test_the_factory_arguments_level_and_levels_belong_to_the_trainer(key: str) -> None:
    text = VALID.replace("[env.args]\n", f"[env.args]\n{key} = 1\n") + CURRICULUM
    with pytest.raises(ConfigError, match=rf"env\.args.*{key}"):
        parse(text)
    assert parse(text.replace(CURRICULUM, "")).env.args[key] == 1
