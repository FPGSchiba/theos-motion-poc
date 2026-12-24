"""Tests of the environment checks and steps of the trainer (§5.3 of the P06 spec)."""

from __future__ import annotations

import json
from typing import Any

import numpy as np
import pytest
import trainer_toy
from gymnasium import spaces
from gymnasium.vector import AutoresetMode, VectorEnv
from gymnasium.vector.utils import batch_space
from motion_trainer.config import EnvConfig
from motion_trainer.envs import EnvInfo, EnvironmentProblem, Step, create, inspect, reset, step

LAYOUT = trainer_toy.LAYOUT_PATH.read_text(encoding="utf-8", newline="")
NAMES = ("direction.cos", "direction.sin", "angular_velocity.rate")
N = 3


class FakeEnv(VectorEnv):
    """A vector environment that replays the results it is given."""

    def __init__(
        self,
        *,
        num_envs: int = N,
        obs_space: spaces.Space | None = None,
        action_space: spaces.Space | None = None,
        autoreset: Any = AutoresetMode.SAME_STEP,
        layout_json: Any = LAYOUT,
        physics_json: Any = "unset",
        reward_terms: Any = "unset",
        resets: list[Any] | None = None,
        steps: list[tuple[Any, Any, Any, Any, dict[str, Any]]] | None = None,
    ) -> None:
        self.num_envs = num_envs
        self.single_observation_space = obs_space or spaces.Box(-np.inf, np.inf, (3,), np.float32)
        self.single_action_space = action_space or spaces.Box(-1, 1, (1,), np.float32)
        self.observation_space = batch_space(self.single_observation_space, num_envs)
        self.action_space = batch_space(self.single_action_space, num_envs)
        self.metadata = {} if autoreset is None else {"autoreset_mode": autoreset}
        if layout_json is not None:
            self.layout_json = layout_json
        if physics_json != "unset":
            self.physics_json = physics_json
        if reward_terms != "unset":
            self.reward_terms = reward_terms
        self._resets = list(resets or [])
        self._steps = list(steps or [])

    def reset(self, *, seed: Any = None, options: Any = None) -> tuple[Any, dict[str, Any]]:
        return self._resets.pop(0), {}

    def step(self, actions: Any) -> tuple[Any, Any, Any, Any, dict[str, Any]]:
        return self._steps.pop(0)


def obs(value: float = 0.5) -> np.ndarray:
    return np.full((N, 3), value, dtype=np.float32)


def result(
    observations: Any = None,
    rewards: Any = None,
    terminated: Any = None,
    truncated: Any = None,
    infos: dict[str, Any] | None = None,
) -> tuple[Any, Any, Any, Any, dict[str, Any]]:
    """One step result; every default is a quiet step."""
    return (
        obs() if observations is None else observations,
        np.ones(N) if rewards is None else rewards,
        np.zeros(N, bool) if terminated is None else terminated,
        np.zeros(N, bool) if truncated is None else truncated,
        infos or {},
    )


def ended(row: int, *, timeout: bool = False, final: Any = None) -> tuple[Any, ...]:
    """A step in which one environment ends; returns (terminated, truncated, infos)."""
    flags = np.zeros(N, bool)
    flags[row] = True
    mask = flags.copy()
    final_obs = np.zeros((N, 3), np.float32) if final is None else final
    infos = {"final_obs": final_obs, "_final_obs": mask}
    return (np.zeros(N, bool) if timeout else flags, flags if timeout else np.zeros(N, bool), infos)


def test_the_pendulum_is_accepted() -> None:
    env = trainer_toy.make(2)
    info = inspect(env, 2)
    assert (info.observation_size, info.action_size) == (3, 1)
    assert info.observation_names == NAMES
    assert info.physics_json is None
    assert info.reward_terms == ()
    assert info.layout_json == LAYOUT


def test_create_calls_the_factory_with_the_arguments() -> None:
    config = EnvConfig(factory="trainer_toy:make", num_envs=2, args={})
    env = create(config)
    assert isinstance(env, VectorEnv)
    assert env.num_envs == 2


def two_dimensions() -> dict[str, Any]:
    return {"obs_space": spaces.Box(-1, 1, (3, 1), np.float32)}


def a_dict_space() -> dict[str, Any]:
    return {"obs_space": spaces.Dict({"a": spaces.Box(-1, 1, (3,), np.float32)})}


def wrong_layout(change: Any) -> dict[str, Any]:
    layout = json.loads(LAYOUT)
    change(layout)
    return {"layout_json": json.dumps(layout)}


REFUSALS = {
    "observation of two dimensions": (two_dimensions(), "observation"),
    "observation is a Dict": (a_dict_space(), "observation"),
    "action Box(-2, 2)": ({"action_space": spaces.Box(-2, 2, (1,), np.float32)}, "action"),
    "autoreset NEXT_STEP": ({"autoreset": AutoresetMode.NEXT_STEP}, "autoreset"),
    "autoreset DISABLED": ({"autoreset": AutoresetMode.DISABLED}, "autoreset"),
    "autoreset missing": ({"autoreset": None}, "autoreset"),
    "other num_envs": ({"num_envs": N + 1}, "num_envs"),
    "no layout_json": ({"layout_json": None}, "layout_json"),
    "layout is not JSON": ({"layout_json": "{nope"}, "layout_json"),
    "layout is not a text": ({"layout_json": 7}, "layout_json"),
    "observation sizes": (
        wrong_layout(lambda lay: lay["observations"][0].update(size=3, components=["a", "b", "c"])),
        "observation",
    ),
    "action sizes": (
        wrong_layout(lambda lay: lay["actions"][0].update(size=2, components=["a", "b"])),
        "action",
    ),
}


@pytest.mark.parametrize(("kwargs", "word"), REFUSALS.values(), ids=REFUSALS.keys())
def test_refusals_name_the_difference(kwargs: dict[str, Any], word: str) -> None:
    with pytest.raises(EnvironmentProblem, match=word):
        inspect(FakeEnv(**kwargs), N)


def test_a_missing_factory_is_refused() -> None:
    for factory in ("no_such_module_xyz:make", "trainer_toy:no_such_function"):
        with pytest.raises(EnvironmentProblem, match=factory):
            create(EnvConfig(factory=factory, num_envs=1, args={}))


def test_a_factory_that_returns_no_vector_env_is_refused() -> None:
    with pytest.raises(EnvironmentProblem, match="VectorEnv"):
        create(EnvConfig(factory="collections:OrderedDict", num_envs=1, args={}))


def make_info(env: FakeEnv) -> EnvInfo:
    return inspect(env, N)


def test_final_obs_in_both_forms() -> None:
    final = np.arange(9, dtype=np.float32).reshape(N, 3)
    terminated, truncated, infos = ended(1, final=final)
    as_objects = np.empty(N, dtype=object)
    as_objects[1] = final[1].copy()
    infos_objects = {"final_obs": as_objects, "_final_obs": infos["_final_obs"]}
    results = []
    for form in (infos, infos_objects):
        env = FakeEnv(steps=[result(terminated=terminated, truncated=truncated, infos=form)])
        results.append(step(env, make_info(env), np.zeros((N, 1)), 5))
    a, b = results
    np.testing.assert_array_equal(a.final_observations, b.final_observations)
    np.testing.assert_array_equal(a.final_observations[1], final[1])
    assert not a.final_observations[[0, 2]].any()
    assert a.final_observations.dtype == np.float32
    np.testing.assert_array_equal(a.done, b.done)
    np.testing.assert_array_equal(a.timed_out, b.timed_out)


def test_an_end_without_final_obs_is_a_problem() -> None:
    terminated, truncated, _ = ended(0)
    env = FakeEnv(steps=[result(terminated=terminated, truncated=truncated)])
    with pytest.raises(EnvironmentProblem, match="final_obs"):
        step(env, make_info(env), np.zeros((N, 1)), 0)


def test_an_ended_row_outside_the_mask_is_a_problem() -> None:
    terminated, truncated, infos = ended(0)
    infos["_final_obs"] = np.array([False, True, False])
    env = FakeEnv(steps=[result(terminated=terminated, truncated=truncated, infos=infos)])
    with pytest.raises(EnvironmentProblem, match="final_obs"):
        step(env, make_info(env), np.zeros((N, 1)), 0)


def test_nan_outside_the_mask_is_ignored() -> None:
    final = np.full((N, 3), np.nan, dtype=np.float32)
    final[0] = [1, 2, 3]
    terminated, truncated, infos = ended(0, final=final)
    env = FakeEnv(steps=[result(terminated=terminated, truncated=truncated, infos=infos)])
    out = step(env, make_info(env), np.zeros((N, 1)), 0)
    assert np.isfinite(out.final_observations).all()
    np.testing.assert_array_equal(out.final_observations[0], [1, 2, 3])


def test_nan_inside_the_mask_names_the_term() -> None:
    final = np.zeros((N, 3), dtype=np.float32)
    final[2, 1] = np.nan
    terminated, truncated, infos = ended(2, final=final)
    env = FakeEnv(steps=[result(terminated=terminated, truncated=truncated, infos=infos)])
    with pytest.raises(EnvironmentProblem, match=r"direction\.sin") as problem:
        step(env, make_info(env), np.zeros((N, 1)), 4)
    assert "environment 2" in str(problem.value)
    assert "iteration 4" in str(problem.value)


def bad_obs(dtype: Any, value: float) -> np.ndarray:
    observations = np.zeros((N, 3), dtype=dtype)
    observations[1, 1] = value
    return observations


NOT_FINITE = {
    "nan": (np.float32, np.nan),
    "inf": (np.float32, np.inf),
    "float64 1e300": (np.float64, 1e300),
}


@pytest.mark.parametrize(("dtype", "value"), NOT_FINITE.values(), ids=NOT_FINITE.keys())
def test_what_is_not_finite_names_iteration_environment_and_term(dtype: Any, value: float) -> None:
    def check(run: Any, message: str) -> None:
        with pytest.raises(EnvironmentProblem) as problem:
            run()
        text = str(problem.value)
        assert "iteration 9" in text
        assert "environment 1" in text
        assert message in text

    env = FakeEnv(resets=[bad_obs(dtype, value)])
    check(lambda: reset(env, make_info(env), 0, 9), "direction.sin")
    env = FakeEnv(steps=[result(observations=bad_obs(dtype, value))])
    check(lambda: step(env, make_info(env), np.zeros((N, 1)), 9), "direction.sin")
    rewards = np.ones(N)
    rewards[1] = np.nan
    env = FakeEnv(steps=[result(rewards=rewards)])
    check(lambda: step(env, make_info(env), np.zeros((N, 1)), 9), "reward")


def test_reset_returns_float32_observations() -> None:
    env = FakeEnv(resets=[obs(0.25).astype(np.float64)])
    out = reset(env, make_info(env), 3, 0)
    assert out.dtype == np.float32
    assert out.shape == (N, 3)


def test_terminated_and_cut_off_counts_as_terminated() -> None:
    flags = np.array([True, False, False])
    infos = {"final_obs": np.zeros((N, 3), np.float32), "_final_obs": flags}
    env = FakeEnv(steps=[result(terminated=flags, truncated=flags, infos=infos)])
    out = step(env, make_info(env), np.zeros((N, 1)), 0)
    assert out.done.tolist() == [True, False, False]
    assert out.timed_out.tolist() == [False, False, False]


def test_a_timeout_is_done_and_timed_out() -> None:
    terminated, truncated, infos = ended(1, timeout=True)
    env = FakeEnv(steps=[result(terminated=terminated, truncated=truncated, infos=infos)])
    out = step(env, make_info(env), np.zeros((N, 1)), 0)
    assert out.done.tolist() == [False, True, False]
    assert out.timed_out.tolist() == [False, True, False]


def test_a_step_has_the_documented_types() -> None:
    env = FakeEnv(steps=[result(rewards=np.arange(N, dtype=np.float64))])
    out = step(env, make_info(env), np.zeros((N, 1)), 0)
    assert isinstance(out, Step)
    assert out.observations.dtype == np.float32
    assert out.rewards.dtype == np.float64
    assert out.final_observations.shape == (N, 3)
    assert out.final_observations.dtype == np.float32
    assert out.done.dtype == bool
    assert out.timed_out.dtype == bool
    assert out.reward_terms is None


def test_physics_and_reward_terms_are_taken_over() -> None:
    physics = '{"rapier": "0.36.1"}'
    terms = np.arange(N * 2, dtype=np.float32).reshape(N, 2)
    env = FakeEnv(
        physics_json=physics,
        reward_terms=("alive", "effort"),
        steps=[result(infos={"reward_terms": terms})],
    )
    info = make_info(env)
    assert info.physics_json == physics
    assert info.reward_terms == ("alive", "effort")
    out = step(env, info, np.zeros((N, 1)), 0)
    assert out.reward_terms is not None
    assert out.reward_terms.dtype == np.float32
    np.testing.assert_array_equal(out.reward_terms, terms)


def test_no_reward_terms_gives_none() -> None:
    env = FakeEnv(physics_json=None, steps=[result()])
    info = make_info(env)
    assert info.physics_json is None
    assert info.reward_terms == ()
    assert step(env, info, np.zeros((N, 1)), 0).reward_terms is None
