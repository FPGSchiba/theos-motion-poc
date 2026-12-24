"""The learner: rsl_rl's PPO behind numpy arrays (spec §4.2).

The only module that imports `rsl_rl` or `tensordict`, so an upgrade touches one file. Random
numbers come from PyTorch's global generator, which the caller seeds.
"""

from __future__ import annotations

import copy
from dataclasses import dataclass
from typing import Any

import numpy as np
import torch
from rsl_rl.algorithms import PPO
from rsl_rl.models import MLPModel
from rsl_rl.storage import RolloutStorage
from tensordict import TensorDict

from motion_trainer.config import ConfigError, NetworkConfig, PpoConfig
from motion_trainer.envs import Step

OBSERVATIONS = "policy"  # the one observation group, read by actor and critic
OBSERVATION_GROUPS = {"actor": [OBSERVATIONS], "critic": [OBSERVATIONS]}


class TimeoutPPO(PPO):
    """PPO that values a cut-off episode by the observation after its last action.

    rsl_rl 6.1.0 uses the observation before it (https://github.com/leggedrobotics/rsl_rl/pull/284).
    """

    def process_env_step(
        self,
        obs: TensorDict,
        rewards: torch.Tensor,
        dones: torch.Tensor,
        extras: dict[str, Any],
    ) -> dict[str, torch.Tensor]:
        """Add `gamma · V(final_obs)` where `time_outs` is set, then record the step.

        `extras` holds `time_outs` (bool `[N]`) and `final_obs` (observations like `obs`).
        """
        others = {k: v for k, v in extras.items() if k not in ("time_outs", "final_obs")}
        time_outs = extras["time_outs"]
        if time_outs.any():
            values = self.critic(extras["final_obs"]).squeeze(-1)
            rewards = torch.where(time_outs, rewards + self.gamma * values, rewards)
        return super().process_env_step(obs, rewards, dones, others)


def resolve_device(name: str) -> torch.device:
    """Return the device, or raise `ConfigError` when this machine or build does not have it."""
    available = {
        "cpu": lambda: True,
        "cuda": torch.cuda.is_available,
        "mps": torch.backends.mps.is_available,
    }
    if name not in available or not available[name]():
        raise ConfigError(f"device {name!r} is not available with PyTorch {torch.__version__}")
    return torch.device(name)


@dataclass(frozen=True)
class UpdateStats:
    """The losses are means over the minibatches of one update.

    `learning_rate` is the one after the update. `policy_std` is the policy's mean spread in the
    last minibatch, before the last optimiser step.
    """

    value_loss: float
    surrogate_loss: float
    entropy_loss: float
    learning_rate: float
    policy_std: float


class Learner:
    """Policy, critic and their PPO update; takes and returns numpy arrays.

    One iteration is `steps_per_env` times `act` and `record`, then one `update`.
    """

    def __init__(
        self,
        ppo: PpoConfig,
        network: NetworkConfig,
        *,
        num_envs: int,
        steps_per_env: int,
        observation_size: int,
        action_size: int,
        device: torch.device,
    ) -> None:
        """Create networks with new weights, the optimiser and the storage of one rollout."""
        self._device = device
        example = self._observations(np.zeros((num_envs, observation_size), np.float32))

        def model(role: str, outputs: int, distribution: dict[str, Any] | None) -> MLPModel:
            return MLPModel(
                example,
                OBSERVATION_GROUPS,
                role,
                outputs,
                network.hidden,
                network.activation,
                obs_normalization=True,
                distribution_cfg=distribution,
            )

        self.algorithm = TimeoutPPO(
            model("actor", action_size, {"class_name": "BetaDistribution"}),
            model("critic", 1, None),
            RolloutStorage("rl", num_envs, steps_per_env, example, [action_size], str(device)),
            num_learning_epochs=ppo.epochs,
            num_mini_batches=ppo.minibatches,
            clip_param=ppo.clip,
            gamma=ppo.gamma,
            lam=ppo.lam,
            value_loss_coef=ppo.value_coef,
            entropy_coef=ppo.entropy_coef,
            learning_rate=ppo.learning_rate,
            max_grad_norm=ppo.max_grad_norm,
            schedule="adaptive",
            desired_kl=ppo.desired_kl,
            device=str(device),
        )

    def _observations(self, array: np.ndarray) -> TensorDict:
        """Copy `[N, obs]` to the device, so the caller may reuse its array."""
        tensor = torch.tensor(array, dtype=torch.float32, device=self._device)
        return TensorDict({OBSERVATIONS: tensor}, batch_size=[len(array)])

    @torch.inference_mode()
    def act(self, observations: np.ndarray) -> np.ndarray:
        """Sample actions in -1..1, float32 `[N, actions]`; the caller owns the array."""
        actions = self.algorithm.act(self._observations(observations))
        return actions.to("cpu", copy=True).numpy()

    @torch.inference_mode()
    def record(self, step: Step, reward_scale: float) -> None:
        """Store what the last actions led to; the scale is applied to the stored rewards only."""
        # float32 before the device: MPS has no float64.
        rewards = (step.rewards * reward_scale).astype(np.float32)
        self.algorithm.process_env_step(
            self._observations(step.observations),
            torch.tensor(rewards, device=self._device),
            torch.tensor(step.done, device=self._device),
            {
                "time_outs": torch.tensor(step.timed_out, device=self._device),
                "final_obs": self._observations(step.final_observations),
            },
        )

    def update(self, observations: np.ndarray) -> UpdateStats:
        """Compute the returns of the full rollout, then learn from it.

        `observations` are the ones after the last recorded step. A rollout that is not full is a
        `RuntimeError`: rsl_rl would learn from the rows of an earlier one.
        """
        storage = self.algorithm.storage
        if storage.step != storage.num_transitions_per_env:
            raise RuntimeError(
                f"the rollout has {storage.step} of {storage.num_transitions_per_env} steps"
            )
        with torch.inference_mode():
            self.algorithm.compute_returns(self._observations(observations))
        losses, stats = self.algorithm.update()
        return UpdateStats(
            value_loss=losses["value"],
            surrogate_loss=losses["surrogate"],
            entropy_loss=losses["entropy"],
            learning_rate=stats["Optimizer/learning_rate"],
            policy_std=stats["Model/mean_policy_std"],
        )

    def state(self) -> dict[str, Any]:
        """Networks, normalisers, optimiser and learning rate, for `torch.save`.

        The tensors are the live ones, on the learner's device: save them before the next update.
        """
        return self.algorithm.save()

    def load(self, state: dict[str, Any]) -> None:
        """Restore what `state` returned, from any device; `state` is not used afterwards."""
        # The networks copy their tensors, the optimiser would go on with the given ones.
        optimizer = copy.deepcopy(state["optimizer_state_dict"])
        self.algorithm.load({**state, "optimizer_state_dict": optimizer}, None, strict=True)

    def policy(self) -> torch.nn.Module:
        """A copy on the CPU in eval mode: raw observations `[N, obs]` to mean actions."""
        return self.algorithm.get_policy().as_onnx().to("cpu").eval()
