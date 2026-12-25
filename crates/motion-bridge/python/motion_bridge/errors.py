"""Errors of the bridge."""

from __future__ import annotations


class EnvironmentFailed(RuntimeError):
    """An environment failed while resetting or stepping."""
