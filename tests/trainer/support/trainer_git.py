"""Git commands for the tests of the trainer, independent of the machine's settings."""

from __future__ import annotations

import subprocess
from pathlib import Path


def git(repo: Path, *args: str) -> str:
    """Run git with an identity of its own and without signing."""
    settings = ("user.name=Test", "user.email=test@example.com", "commit.gpgsign=false")
    options = [part for setting in settings for part in ("-c", setting)]
    done = subprocess.run(
        ["git", *options, *args], cwd=repo, check=True, capture_output=True, encoding="utf-8"
    )
    return done.stdout.strip()
