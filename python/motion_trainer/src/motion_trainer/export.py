"""Export a policy to ONNX, in the form the Rust crate `motion-policy` plays (§6.2, §6.3)."""

from __future__ import annotations

import contextlib
import copy
import logging
from collections.abc import Iterator
from pathlib import Path

import onnx
import torch

OPSET = 18
INPUT_NAME = "obs"
OUTPUT_NAME = "actions"
# The name of the argument of rsl_rl's ONNX wrapper, which `dynamic_shapes` is keyed by.
_WRAPPER_ARGUMENT = "x"

log = logging.getLogger(__name__)
_REGISTRY_LOGGER = "torch.onnx._internal.exporter._registration"
_TORCHVISION_NOTE = "torchvision is not installed."


class _NotTorchvision(logging.Filter):
    """Drops the exporter's note that it skips the ops of `torchvision`."""

    def filter(self, record: logging.LogRecord) -> bool:
        return not record.getMessage().startswith(_TORCHVISION_NOTE)


@contextlib.contextmanager
def _without_torchvision_note() -> Iterator[None]:
    """The exporter logs a warning per `torchvision` op on every export when that package is
    absent. The policy has no such op and the package is not a dependency, so the four lines
    are noise; this drops exactly them, for the call only."""
    registry = logging.getLogger(_REGISTRY_LOGGER)
    drop = _NotTorchvision()
    registry.addFilter(drop)
    try:
        yield
    finally:
        registry.removeFilter(drop)


def export_onnx(policy: torch.nn.Module, observation_size: int, path: Path) -> None:
    """Write `policy` (raw observations `[N, obs]` to actions `[N, actions]`) to `path`.

    The batch is a dynamic dimension and the weights are inside the file. `graph.value_info` is
    deleted: the exporter notes inner shapes with the symbol `batch`, and `tract` refuses the
    file when its input is pinned to a number (§6.3). The export runs on a CPU copy.
    """
    model = _cpu_copy(policy)
    example = torch.zeros(2, observation_size, dtype=torch.float32)
    path.parent.mkdir(parents=True, exist_ok=True)
    with torch.inference_mode(), _without_torchvision_note():
        torch.onnx.export(
            model,
            (example,),
            str(path),
            input_names=[INPUT_NAME],
            output_names=[OUTPUT_NAME],
            opset_version=OPSET,
            dynamo=True,
            external_data=False,
            dynamic_shapes={_WRAPPER_ARGUMENT: {0: torch.export.Dim("batch")}},
            report=False,
            verbose=False,
        )
    graph = onnx.load(str(path))
    del graph.graph.value_info[:]
    onnx.save(graph, str(path))
    log.info("exported the policy to %s", path)


def _cpu_copy(policy: torch.nn.Module) -> torch.nn.Module:
    """An independent eval-mode copy on the CPU, so the learner's policy is left alone."""
    return copy.deepcopy(policy).to("cpu").eval()
