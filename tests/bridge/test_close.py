"""Closing a batch, dropping it, and several Python threads on one batch."""

from __future__ import annotations

import gc
import threading
import time
import weakref
from collections.abc import Callable

import numpy as np
import pytest
import standin_model as model
from gymnasium.error import ClosedEnvironmentError

SEED = 7
TIMEOUT = 60


class _Thread:
    """A daemon thread whose exception is raised where it is joined."""

    def __init__(self, body: Callable[[], None]) -> None:
        self._body = body
        self._errors: list[BaseException] = []
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def _run(self) -> None:
        try:
            self._body()
        except BaseException as error:
            self._errors.append(error)

    def join(self) -> None:
        self._thread.join(timeout=TIMEOUT)
        assert not self._thread.is_alive(), "the thread hangs"
        for error in self._errors:
            raise error


# AC: MP-05.2
def test_close_twice_and_before_the_first_reset() -> None:
    """Closing needs no reset, and closing again does nothing, in the native class too."""
    env = model.make(2)
    env.close()
    env.close()
    env._native.close()
    assert env.closed
    assert env.base_seed is None


# AC: MP-05.2
def test_every_call_after_close_raises_closed_environment_error() -> None:
    """Reset and step raise it whatever they are given; the base seed stays readable."""
    env = model.make(2)
    env.reset(seed=SEED)
    env.close()
    calls: list[Callable[[], object]] = [
        env.reset,
        lambda: env.reset(seed=1),
        lambda: env.reset(seed=-1),
        lambda: env.reset(options={"reset_mask": None}),
        lambda: env.step(model.outputs(2, 1)),
        lambda: env.step(np.zeros(5)),
        # `close` can come between the check of the wrapper and the native call.
        lambda: env._native.reset(1),
        lambda: env._native.step(model.outputs(2, 1)),
    ]
    for call in calls:
        with pytest.raises(ClosedEnvironmentError):
            call()
    assert env.base_seed == SEED


# AC: MP-05.2
def test_a_batch_that_is_only_dropped() -> None:
    """The garbage collector may be what drops a batch, and a new one works afterwards."""
    env = model.make(4, threads=2)
    env.reset(seed=SEED)
    env.step(model.outputs(4, 1))
    dropped = weakref.ref(env)
    cycle: list[object] = [env]
    cycle.append(cycle)
    del env, cycle
    gc.collect()
    assert dropped() is None
    env = model.make(4, threads=2)
    env.reset(seed=SEED)
    obs, *_ = env.step(model.outputs(4, 1))
    np.testing.assert_array_equal(obs[:, 4], np.ones(4))


# AC: MP-05.2
def test_two_threads_step_one_batch() -> None:
    """The threads take turns: every step is made once and returned to one of them."""
    env = model.make(4, threads=2)
    env.reset(seed=SEED)
    start = threading.Barrier(2)
    counts: list[list[float]] = [[], []]

    def step(mine: list[float]) -> None:
        start.wait(timeout=TIMEOUT)
        for _ in range(200):
            obs, *_ = env.step(model.outputs(4, 1))
            assert (obs[:, 4] == obs[0, 4]).all()
            mine.append(float(obs[0, 4]))

    threads = [_Thread(lambda mine=mine: step(mine)) for mine in counts]
    for thread in threads:
        thread.join()
    assert [len(mine) for mine in counts] == [200, 200]
    assert sorted(counts[0] + counts[1]) == list(range(1, 401))


# AC: MP-05.2
def test_close_while_another_thread_steps() -> None:
    """The step that runs finishes, and the next one finds the batch closed."""
    env = model.make(4, threads=2, work=20_000)
    env.reset(seed=SEED)
    stepped = threading.Event()
    stop = threading.Event()
    ends: list[ClosedEnvironmentError] = []

    def step() -> None:
        try:
            while not stop.is_set():
                env.step(model.outputs(4, 1))
                stepped.set()
        except ClosedEnvironmentError as error:
            ends.append(error)

    thread = _Thread(step)
    try:
        assert stepped.wait(timeout=TIMEOUT)
        env.close()
        thread.join()
    finally:
        stop.set()
    assert len(ends) == 1


# AC: MP-05.3
def test_the_gil_is_released_during_a_step() -> None:
    """While one thread is inside a long step, the main thread keeps running Python."""
    env = model.make(1, work=80_000_000)
    env.reset(seed=SEED)
    before, after = threading.Event(), threading.Event()

    def long_step() -> None:
        before.set()
        try:
            env.step(np.zeros((1, model.ACTION_SIZE), dtype=np.float32))
        finally:
            after.set()

    worker = _Thread(long_step)
    looks = 0
    deadline = time.monotonic() + TIMEOUT
    while not after.is_set() and time.monotonic() < deadline:
        time.sleep(0.01)
        if before.is_set() and not after.is_set():
            looks += 1
    worker.join()
    assert looks >= 3
