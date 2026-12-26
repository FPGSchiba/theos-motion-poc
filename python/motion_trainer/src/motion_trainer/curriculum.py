"""The judgement of a curriculum: when a level is passed and which level comes next (spec §5.7).

Pure numbers: no PyTorch and no environment. The trainer does not know what a level means; it only
counts how the episodes of a segment ended.
"""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Segment:
    """How one segment went; this is the content of `curriculum.json`.

    `success` is the share of the episodes that ended in the segment and were cut off by their time
    limit, and `None` when no episode ended.
    """

    level: int
    success: float | None
    episodes: int
    passed: bool


def judge(level: int, timed_out: int, episodes: int, num_envs: int, success: float) -> Segment:
    """Judge a segment played on `level`: `timed_out` of `episodes` ended by their time limit.

    The level is passed when the share reaches `success` and at least `num_envs` episodes ended;
    fewer would say too little. Without an episode nothing is passed, also at a limit of 0.
    """
    if episodes == 0:
        return Segment(level, None, 0, False)
    share = timed_out / episodes
    return Segment(level, share, episodes, share >= success and episodes >= num_envs)


def next_level(segment: Segment | None, levels: int) -> int:
    """The next level: 1 without a segment, one more after a pass, never above `levels`."""
    if segment is None:
        return 1
    return min(segment.level + 1, levels) if segment.passed else segment.level
