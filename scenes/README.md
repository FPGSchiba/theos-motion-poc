# scenes

The fixed scenes and the plans of `motion sweep` (P08 spec §5.6 to §5.8).

| File | What it is |
|---|---|
| `walk-flat` | the walk on flat ground, 30 s |
| `walk-bumps-1` … `-5` | the walk on bumpy ground, ground seeds 1 … 5, 30 s: the five scenes of the grid |
| `walk-shoves-1` … `-3` | the walk on bumpy ground (seeds 6 … 8) with shoves on the chest |
| `walk-punch` | the walk on flat ground with `cross_right` laid over it from step 120; run 100 times from different steps of the walk |
| `r1.sweep.ron` | the plan of result question R1: 120 settings of the helper |
| `pgs.sweep.ron` | the plan that settles `internal_pgs_iterations`: one setting, named in advance |

The ten scenes are the "fixed scenes" of R1, R3 and MP-11.1, and R1 compares settings on them. **They
and the grid of `r1.sweep.ron` do not change after the first full run.** Every scene uses the helper
of §5.7 (hips at 0.95 m, 10000 N/m with damping 1000, 500 N up, 400 N sideways, 400 N·m upright) and
the clips `walk.clip.json` and `cross_right.clip.json` from `motion fetch-clips`.

## Running a plan

From the root of the repository; every path is relative to the current folder, and the clips must be
in `data/`.

```text
motion sweep --plan scenes/r1.sweep.ron --out docs/results/r1.json \
             --recordings runs/r1 --strikes runs/r1/strikes

motion sweep --plan scenes/pgs.sweep.ron --internal-pgs-iterations 4 --out runs/pgs-4.json
```

Run the second with 1, 2, 4 and 8 iterations, and `motion bench --internal-pgs-iterations <n>` for
the step time. Nothing that exists is overwritten: pick files that are not there yet.
