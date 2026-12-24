"""The stand-in is itself an environment that keeps the promises of the trait."""

from __future__ import annotations

import json
from typing import Any

import pytest
from motion_bridge_standin import _native


# AC: MP-05.4
@pytest.mark.parametrize(
    "config",
    [{}, {"terminate_after": 5}, {"truncate_after": 5}],
    ids=["no end", "termination", "truncation"],
)
def test_the_stand_in_keeps_the_promises_of_an_environment(config: dict[str, Any]) -> None:
    """The Rust check of `motion-env` finds nothing."""
    _native.check_conformance(json.dumps(config))


# AC: MP-05.4
def test_a_broken_promise_is_reported() -> None:
    """The check really runs: a fault in the second step is a violation with its text."""
    fault = {"env": 0, "step": 2, "kind": "error"}
    with pytest.raises(RuntimeError, match="step 2"):
        _native.check_conformance(json.dumps({"faults": [fault]}))
