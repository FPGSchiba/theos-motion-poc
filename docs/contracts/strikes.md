# Strike report format

A strike report says what a limb did at the peak of its speed: how fast, in which direction, how
much momentum it had built up and how much the helper held the body up at that moment. P07 builds
its detector from this page and P08 reads the reports, so the definition below is the contract.

- **File name:** `<name>.strikes.json`, JSON, written by a program.
- **Example:** [`examples/punch.strikes.json`](examples/punch.strikes.json), three attempts of the
  part `hand` with two strikes, so that the second attempt missed.
- **Code:** `motion_formats::strike` has `load`, `save` (indented JSON) and `validate`.
- **Version:** 1. A file of another version is refused; there is no migration.

Metres, kilograms, seconds, radians, newtons. Y is up and a character faces +Z. Time is counted in
physics steps: step `n` covers `n·dt` to `(n+1)·dt`, the first step is 0, and everything measured
in step `n` belongs to its end, the time `(n+1)·dt`. Parts are named by name, as scenes do, so that
a report can be read without its episode.

## Keys

The top level and the keys that every format has:

| Key | Content |
|---|---|
| `format` | always `"strikes"` |
| `version` | always `1` |
| `episode` | the file name of the episode the strikes are from, not empty |
| `detection` | the settings the strikes were found with |
| `attempts?` | the punches that were started, given by the caller; see "With and without attempts" |
| `strikes` | the strikes found, possibly none |

The settings. They have no default here: P07 and P08 choose them, and every report records them.

| Key | Content |
|---|---|
| `min_speed` | m/s, 0 or more: the least speed of the tip relative to the pelvis that counts in a search |
| `min_gap` | steps: a step exactly `min_gap` steps from a strike is inside its window, so strikes of one part found by a search are at least `min_gap + 1` steps apart |
| `window` | steps, 1 or more: how far back `momentum_change` looks |

One attempt:

| Key | Content |
|---|---|
| `part` | the name of the striker part that throws the punch, not empty |
| `first_step` | the first step in which the strike may be |
| `last_step` | the last step in which the strike may be, not before `first_step` |

One strike:

| Key | Content |
|---|---|
| `attempt?` | the index of its attempt in `attempts`; set exactly when the report has `attempts` |
| `part` | the name of the tip, not empty |
| `step` | the step of the peak, not in the first `window` steps |
| `velocity` | the tip's velocity in the world, m/s |
| `relative_velocity` | the tip's velocity minus the pelvis's, in the world frame, m/s |
| `momentum_change` | the limb's momentum at `step` minus that at `step - window`, kg·m/s |
| `direction` | the unit vector from the shoulder to the tip's centre at `step`, in the world |
| `helper_share` | the upward helper force in that step over the body's weight, 0 or more |

Optional keys are left out of the file when they are not set.

## Definition

This is what a strike is. The detector of P07 finds exactly these, and a file that does not follow
it is not a strike report of this format.

- The **tip** is a part with the role `Striker`. Its **limb** is the chain of parts from the tip up
  to, but without, the part with the role `Chest` or `Pelvis`, whichever comes first. The
  **shoulder** is the anchor of the joint between the limb and that part.
- The **speed** is that of the tip relative to the pelvis: the length of the tip's velocity minus
  the pelvis's velocity, both of the parts' centres, in the world frame. So walking adds nothing.
- Only steps in which the limb **extends** count: `relative_velocity · direction > 0`. That leaves
  out the way back, which can be faster than the punch.
- **Without attempts**, a strike is an extending step whose speed is at least `min_speed` and the
  highest of all extending steps within `min_gap` steps on both sides (those exactly `min_gap`
  away included, and of the same part only, so two strikes of one part found are at least
  `min_gap + 1` steps apart). This is a search: a fast arm
  swing can be found too.
- **With attempts**, each has at most one strike: the extending step of highest speed from
  `first_step` to `last_step`, whatever its speed. An attempt without one stays without; it counts
  as a miss. R1 and R4 use attempts, because a spread over the successful punches only would look
  better than it is.
- The earliest step wins a tie. The first `window` steps of an episode do not count.
- `velocity` is the tip's in the world; `relative_velocity` the difference above.
- `momentum_change` is the limb's momentum (sum of mass times velocity) at `step` minus that at
  `step - window`, in kg·m/s. It is the momentum built up before the peak, not what a hit delivers;
  for a limb that starts at rest it follows the peak speed closely, which a reading of R1 has to
  consider.
- `direction` is the unit vector from the shoulder to the tip's centre at `step`, in the world.
- `helper_share` is the upward helper force in that step, at least 0, over the body's weight.

## With and without attempts

- With `attempts`, each strike names its attempt by index, lies within its steps and is of its
  part, and an attempt has at most one strike. Attempts that missed have none. The strikes may be
  in any order, and `min_speed` and `min_gap` are recorded but not checked, because the caller
  chose the steps.
- An empty `attempts` list is a report with attempts, and so it has no strikes with an index.
- Without `attempts`, the strikes are in the order of their steps (two strikes may share a step),
  have no `attempt`, are not closer than `min_gap` steps to the previous strike of the same part,
  wherever that is in the list (the validator refuses only a smaller distance; a search gives at
  least `min_gap + 1`), and have a speed of at least `min_speed`. A speed within 1e-4 m/s below
  `min_speed` is accepted, which absorbs the rounding of `f32` files.
- `validate` cannot see the episode, so it does not check that a strike is the highest one of its
  range. It checks what the file itself shows.

## Rejected

Each is reported with the path of the key, as `strikes[1].direction`:

- an empty `episode`, an empty part name;
- a `min_speed` that is negative or not finite; a `window` of 0; a strike in the first `window`
  steps;
- a number of a strike that is not finite; a `direction` that is not of length 1 (within 1e-3); a
  `helper_share` that is negative;
- a strike that does not extend: `relative_velocity · direction` is 0 or negative;
- without attempts: strikes out of the order of their steps; two strikes of a part closer than
  `min_gap`; a strike slower than `min_speed`; a strike with an `attempt`;
- with attempts: a strike without `attempt`, or with one that is not an index of `attempts`; a
  second strike for one attempt (reported at the later strike); a strike outside the steps of its
  attempt, or of another part; an attempt whose `last_step` is before its `first_step`;
- an unknown key, a missing key, a negative or fractional step count, a wrong `format` or `version`.
