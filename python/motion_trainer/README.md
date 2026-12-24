# motion-trainer

The PPO trainer of theos-motion-poc (phase P06). It reads a TOML config, trains a policy on a
Gymnasium vector environment with rsl_rl, writes checkpoints and a log to a run folder, and exports
the policy to ONNX. Usage is documented here once the command line exists.
