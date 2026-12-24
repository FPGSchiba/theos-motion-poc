"""The trainer of P06 accepts a batch of the bridge and reads what the batch reports."""

from __future__ import annotations

import standin_model as model
from motion_trainer import envs


# AC: MP-05.1
def test_the_trainer_inspects_a_bridge_batch() -> None:
    """`inspect` takes a stand-in batch and hands back its layout, physics and reward terms."""
    env = model.make(3, physics=True)
    try:
        info = envs.inspect(env, 3)
        assert info.layout_json == env.layout_json
        assert info.physics_json == env.physics_json
        assert info.physics_json is not None
        assert info.reward_terms == env.reward_terms == ("alive", "effort")
        assert info.observation_size == model.OBSERVATION_SIZE
        assert info.action_size == model.ACTION_SIZE
    finally:
        env.close()
