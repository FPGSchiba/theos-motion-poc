"""The bench of steps per second by threads writes a valid results file."""

from __future__ import annotations

import json
import math
import os
import types
from pathlib import Path

import bench
import motion_bridge_standin
import pytest
from motion_bridge import BridgeVectorEnv
from motion_bridge_standin import _native


# AC: MP-05.3
def test_the_bench_writes_a_valid_results_file(tmp_path: Path) -> None:
    """Four environments, 5 steps, 1 and 2 threads: the keys and two values come out."""
    out = tmp_path / "nested" / "bench.json"
    bench.main(["--out", str(out), "--num-envs", "4", "--steps", "5", "--max-threads", "2"])
    text = out.read_text(encoding="utf-8")
    assert text.endswith("}\n")
    assert not text.endswith("\n\n")
    results = json.loads(text)
    assert results["format"] == "results"
    assert results["version"] == 1
    assert "question" not in results
    assert "bench.py" in results["command"]
    assert len(results["commit"]) == 40
    assert results["physics"] == {
        "not_used": {"reason": "a stand-in environment was stepped, no Rapier world"}
    }
    assert results["seeds"] == [0]
    values = results["values"]
    assert [value["name"] for value in values] == ["steps_per_second"] * 2
    assert [value["unit"] for value in values] == ["1/s"] * 2
    assert [value["conditions"] for value in values] == [
        {"num_envs": 4, "threads": 1},
        {"num_envs": 4, "threads": 2},
    ]
    assert all(math.isfinite(value["value"]) and value["value"] > 0 for value in values)


# AC: MP-05.3
def test_the_bench_covers_one_to_all_threads() -> None:
    """Without a limit the thread counts are 1 up to those of a default batch."""
    env = motion_bridge_standin.make("standin", 1)
    threads = env.threads
    env.close()
    assert bench.thread_counts(None) == list(range(1, threads + 1))
    assert bench.thread_counts(3) == [1, 2, 3]


# AC: MP-05.3
def test_a_value_that_is_not_finite_is_refused(tmp_path: Path) -> None:
    """`write_bench` validates first: an infinite value raises `ValueError` and writes nothing."""
    out = tmp_path / "bench.json"
    with pytest.raises(ValueError, match="finite"):
        _native.write_bench(str(out), ["bench.py"], str(Path.cwd()), 0, 4, [(1, math.inf)])
    assert not out.exists()
    assert list(tmp_path.iterdir()) == []


# AC: MP-05.3
@pytest.mark.parametrize("option", ["--steps", "--num-envs", "--max-threads"])
@pytest.mark.parametrize("value", ["0", "-5"])
def test_a_count_below_one_is_refused(tmp_path: Path, option: str, value: str) -> None:
    """`--steps`, `--num-envs` and `--max-threads` take whole numbers from 1; no file is written."""
    out = tmp_path / "bench.json"
    with pytest.raises(SystemExit):
        bench.main(["--out", str(out), f"{option}={value}"])
    assert list(tmp_path.iterdir()) == []


# AC: MP-05.3
def test_the_default_batch_uses_every_processor_it_may() -> None:
    """The default covers more than one thread where the process may use more than one CPU."""
    cpus = os.process_cpu_count() or 1
    env = motion_bridge_standin.make("standin", 1)
    threads = env.threads
    env.close()
    assert threads >= 1
    assert cpus == 1 or threads > 1


# AC: MP-05.3
def test_the_speed_is_environment_steps_over_seconds(monkeypatch: pytest.MonkeyPatch) -> None:
    """4 environments, 5 steps in 2 s (clock 10.0 then 12.0) are 10 steps per second."""
    clock = iter([10.0, 12.0])
    monkeypatch.setattr(bench, "time", types.SimpleNamespace(perf_counter=lambda: next(clock)))
    configs: list[str] = []
    make = motion_bridge_standin.make

    def recording_make(
        task: str, num_envs: int, config: str = "{}", threads: int | None = None
    ) -> BridgeVectorEnv:
        configs.append(config)
        return make(task, num_envs, config, threads)

    monkeypatch.setattr(motion_bridge_standin, "make", recording_make)
    assert bench.steps_per_second(4, 5, 1) == (1, 10.0)
    assert [json.loads(config) for config in configs] == [{"work": bench.WORK}]
