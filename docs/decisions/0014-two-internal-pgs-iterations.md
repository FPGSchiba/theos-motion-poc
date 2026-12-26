# 0014 · Two internal PGS iterations

## Status

proposed · 2026-12-26 · Jann chose 2 from the measurements of P08 (phase spec §5.7); accepted when
Jann merges this decision.

## Decision

`internal_pgs_iterations` (Rapier's `IntegrationParameters::num_internal_pgs_iterations`) is **2**
in the standard physics settings, `motion_sim::settings::standard()`. Every other key of G1 stays as
it is. R1, every training run and every exported policy from here on use 2.

## Why

Rapier's default is 1. With 1, motors are softer under load than the body file asks: P02 measured
the human's left elbow, arm free, at 0.81 rad under 60 N·m where the body file asks for 0.20 rad.
P08 ran `scenes/pgs.sweep.ron` and `motion bench` with 1, 2, 4 and 8 iterations on one machine
(macOS, Apple silicon) with nothing else running:

| Iterations | Step, 1 doll | Joint error on bumps | Helper share | Peak fist speed over the clip's | Spread | Elbow under load |
|---|---|---|---|---|---|---|
| 1 | 0.095 ms | 11.1 cm | 69.9 % | 125 % | 7.2 % | 0.81 rad |
| **2** | 0.118 ms | 11.0 cm | 70.6 % | 111 % | 3.7 % | not measured |
| 4 | 0.166 ms | 14.0 cm | 71.0 % | 103 % | 3.9 % | 0.39 rad |
| 8 | 0.265 ms | 14.9 cm | 71.1 % | 99 % | 3.8 % | not measured |

2 takes most of the gain in the punch (overshoot 125 % down to 111 %, spread halved) for 24 % more
step time, and the walk follows its clip as well as with 1. The spec expected 4 at about a fifth
more time; measured, 4 costs 75 % more and follows the walk worse.

## Options considered

- **1, Rapier's default:** fastest, but the punch overshoots its clip by a quarter and spreads twice
  as much.
- **4, the spec's recommendation:** the punch follows its clip closest, but the walk's joint error
  grows by a quarter and a step costs 75 % more.
- **8:** no gain over 4, almost three times the step time of 1.

## Consequences

- `settings::standard()` sets 2 in a small code PR after this decision (P08 spec §5.7 step 4). The
  test `the_standard_settings_are_those_of_g1` then compares this key with 2 instead of Rapier's
  default; that is a changed setting, not a weaker test.
- R1 runs on `main` after that PR, and its results file records 2 in its physics settings.
- Settings are compared when a run or policy is loaded (engineering directive 6), so anything
  recorded with 1 is told apart from the standard; no results file or policy of that kind is
  committed.
- The elbow under load is still softer than the body file asks; the motors' gains are not tuned here.
