# Engine feature probes, stage 8 (16 Dec 2026)
Cloud VM, 2 vCPU, no GPU, NOT the target PC. Doll and probe code copied from stage 7 (`../runtime/physics`), modes `ver`, `leash`, `split` added.
- `probe/`: Rapier 0.36.1. `cargo build --release`, then `ragdoll-probe leash|split|ver`. Change the version in `Cargo.toml` to compare
  releases. For 0.33 and 0.34 remove the `simd8` feature line and the two `warmstart_joints` assignments. 0.32 has no `PhysicsWorld`, not run.
- `leash`: motors follow a simple sine gait, one capped force and torque on the pelvis, no learning, no balance logic.
- `split`: upward and horizontal force capped separately; sideways shove on the chest at 4 s for 0.2 s.
- `ver`: strike, drop and joint gap at the same settings on each version. Impulse joints 60 Hz / 8 iterations, multibody 60 Hz / 4.
Limits: one run per row, deterministic. The gait is NOT a real clip. The doll has no joint limits. `back_within_10cm` in leash.csv is
not meaningful on bumps, because the undisturbed error already passes 10 cm.
