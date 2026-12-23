# Runtime probes, stage 7 (16 Dec 2026)

Cloud VM, 2 vCPU Intel Xeon (model 173, AVX-512, 2.7 GHz reported), no GPU. NOT the target PC. See `out/machine.txt`.

- `physics/`: Rapier 0.36.1, 15-body doll, no joint limits, no balance control (the dolls fall and thrash).
  `RUSTFLAGS="-C target-cpu=native" cargo build --release`, then `ragdoll-probe time|gap|strike|drop|attach|hash`.
  `CCD_OFF=1` switches continuous collision detection off (used for half of `out/gap.csv`).
  Features `det`, `par`, `simd8` map to Rapier's own features.
- `mujoco/compare.py`: same doll in MuJoCo 4.1.0 (`pip install mujoco`).
- `inference/`: `mkdir -p models && python3 make_models.py` writes random-weight networks, then build and run.
  ONNX Runtime is loaded from `ORT_DYLIB_PATH`; run pinned: `taskset -c 0`, `RAYON_NUM_THREADS=1`.
- `out/`: raw output. Times are per 1/60 s of game time. Gap = distance between two joint anchors that should coincide.

`out/hash-features.txt`: the `det` builds give the same hash with native and plain x86-64 code, with and without `par`.
The first 1 s of each run is left out of timings. One run per row, except inference (two runs).
