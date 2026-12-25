"""Checks of what Python passes to a batch; nothing is converted silently.

Every module built on the bridge checks the counts of its `make` with `check_counts`.
"""

from __future__ import annotations

import operator
import sys
from typing import TYPE_CHECKING, Any

import numpy as np

if TYPE_CHECKING:
    from numpy.typing import NDArray

MAX_SEED = 2**64 - 1


def _whole_number(value: Any) -> int | None:
    """Return an integer of Python or NumPy as an `int`, and `None` for anything else."""
    if isinstance(value, bool):
        return None
    try:
        return operator.index(value)
    except TypeError:
        return None


def _check_count(name: str, value: Any) -> int:
    count = _whole_number(value)
    if count is None or not 1 <= count <= sys.maxsize:
        raise ValueError(f"{name} must be a whole number from 1 to {sys.maxsize}, not {value!r}")
    return count


def check_counts(num_envs: Any, threads: Any) -> tuple[int, int | None]:
    """Return the number of environments and of threads, which may be `None`.

    Raises:
        ValueError: One of them is not a whole number from 1; `True` is none either.
    """
    return (
        _check_count("num_envs", num_envs),
        None if threads is None else _check_count("threads", threads),
    )


def check_seed(seed: Any) -> int:
    """Return the base seed of a reset.

    Raises:
        TypeError: It is a list or anything else that holds several seeds.
        ValueError: It is not a whole number from 0 to 2^64 - 1; `True` is none either.
    """
    if hasattr(seed, "__iter__") and not isinstance(seed, (str, bytes)):
        raise TypeError(
            f"seed must be one whole number for the whole batch, not {type(seed).__name__}"
        )
    number = _whole_number(seed)
    if number is None or not 0 <= number <= MAX_SEED:
        raise ValueError(f"seed must be a whole number from 0 to 2^64 - 1, not {seed!r}")
    return number


def check_options(options: Any) -> None:
    """Accept no options and empty ones.

    Raises:
        ValueError: There are options; the bridge has none.
    """
    if options is None or (isinstance(options, dict) and not options):
        return
    raise ValueError(
        "options must be None or empty: episodes restart in the step that ends them, "
        "so there is no `reset_mask`"
    )


def check_actions(actions: Any, num_envs: int, action_size: int) -> NDArray[np.float32]:
    """Return the actions in C order, copied only when they are not.

    Whether every number is finite is checked in Rust, which knows the names of the components.

    Raises:
        TypeError: They are not a NumPy array of float32; no element type is converted.
        ValueError: Their shape is not `[num_envs, action_size]`.
    """
    if not isinstance(actions, np.ndarray):
        raise TypeError(f"actions must be a NumPy array, not {type(actions).__name__}")
    if actions.dtype != np.float32:
        raise TypeError(f"actions must be float32, not {actions.dtype}")
    if actions.shape != (num_envs, action_size):
        raise ValueError(
            f"actions has the shape {list(actions.shape)}, {[num_envs, action_size]} is needed"
        )
    return np.require(actions, requirements=["C_CONTIGUOUS", "ALIGNED"])
