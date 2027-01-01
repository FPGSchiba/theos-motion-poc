# Results format and physics settings

A results file holds the numbers of one run and everything needed to repeat it: the command, the git
commit, the machine, the physics settings and the seeds. Sweeps, benches and evaluations all use it,
and the check `results` (`cargo xtask results-check`) judges every file in `docs/results/` with it.

- **File name:** `docs/results/<name>.json`, text in JSON. Written by a command, never by hand.
  Python may write one too.
- **Example:** [`examples/sweep.results.json`](examples/sweep.results.json), a synthetic sweep whose
  command says it is not a measurement.
- **Code:** `motion_formats::results` has `load`, `save` (indented JSON) and `validate`;
  `motion_formats::physics` has `PhysicsSettings`; `motion_formats::conditions` has `Conditions`.
- **Version:** 1. A file of another version is refused. **Results are one of two exceptions to
  one version per format** (scenes are the other, see [`README.md`](README.md)): they are committed
  and may come from long runs, so a new version of the format keeps the old type, physics settings
  included, readable as it was, and the validator goes on accepting every version it ever had.

## Keys

The top level and the keys that every format has:

| Key | Content |
|---|---|
| `format` | always `"results"` |
| `version` | always `1` |
| `question?` | the result question the numbers answer: `R1`, `R2`, `R3` or `R4` |
| `command` | the command line as typed, not empty |
| `commit` | the full git commit: 40 lower-case hex digits |
| `dirty` | whether tracked files had changes at that commit; a dirty file is allowed and shown |
| `machine` | where the run was made |
| `physics` | the physics settings, or why there are none |
| `seeds` | the seeds used, a list of whole numbers |
| `values` | the measured values, at least one |

The machine:

| Key | Content |
|---|---|
| `os` | the operating system, not empty |
| `arch` | the processor architecture, not empty |
| `cpu` | the processor's name, not empty |
| `cores` | the number of cores, above 0 |

One measured value:

| Key | Content |
|---|---|
| `name` | what was measured, not empty |
| `value` | the number, finite |
| `unit` | its unit as free text, not empty |
| `conditions?` | a map from a name to a text or a number; below |

The words that are values and not keys, inside `physics`:

| Variant | Content |
|---|---|
| `rapier` | the settings of a Rapier world, the keys of the next table |
| `not_used` | `{"reason": "…"}`: no Rapier world took part; the reason is not empty |

## Physics settings

The settings are part of the results and of the episode format, and the simulation (P02) sets
exactly these; every other setting of Rapier stays at the default of the recorded version. A phase
that wants to change another one adds it here first. Each key names the field of Rapier 0.36.1 it
stands for.

| Key | Content |
|---|---|
| `rapier_version` | the version of `rapier3d` that ran, not empty |
| `features` | the enabled cargo features of `rapier3d`, `default` replaced by the features it lists, without those another enabled feature turns on; sorted, each once; compared with `==`. Example for 0.36.1: `["dim3", "f32", "std"]` (`alloc` is left out: `std` turns it on) |
| `steps_per_second` | above 0; `dt` is `1 / steps_per_second` (`IntegrationParameters::dt`) |
| `gravity` | `[x, y, z]` in m/s², finite; the vector given to `PhysicsPipeline::step` |
| `joints` | `Impulse` (`ImpulseJointSet`) or `Multibody` (`MultibodyJointSet`) |
| `solver_iterations` | above 0 (`IntegrationParameters::num_solver_iterations`) |
| `internal_pgs_iterations` | `IntegrationParameters::num_internal_pgs_iterations` |
| `stabilization_iterations` | `IntegrationParameters::num_internal_stabilization_iterations` |
| `warmstart_joints` | `IntegrationParameters::warmstart_joints` |
| `max_ccd_substeps` | `IntegrationParameters::max_ccd_substeps` |

The validator describes what ran: it does not require the values of G1 (60 steps per second, impulse
joints, 8 solver iterations).

`PhysicsSettings` compares with `==`, and `differences(&other)` lists the keys that differ, in this
order, for the message when a policy or a recording is loaded under other settings. It takes both
values apart field by field, so a new key does not compile until it is compared.

**For policies** the settings also have a JSON text of their own: `to_json` writes it on one line
and `from_json` reads it. It is a value without `format` and `version`, and the keys are those
above. The bridge (P05) hands it to Python, the trainer (P06) stores it unchanged beside the
checkpoint and the ONNX file, and Rust compares it when it loads the policy. Python never interprets
it. Reading refuses unknown keys and text after the value, and validates; writing validates.

## Conditions

`conditions` tells the points of a sweep apart: `{"max_up_force": 300, "scene": "bumps-1"}`. The
contents are the names and values of the sweep, so the contents are not keys of this page.

- A value is a text or a number, written bare. A whole number in a file is read as the same number
  written with a point, so `300` and `300.0` are the same condition. A text and a number are
  different values: `"300"` is not `300`. A boolean, a list or `null` is refused. A whole number
  above 2^53 is rounded when it is read, so two of them can become the same point: write such values
  (large seeds) as text.
- Names are not empty and numbers are finite (a number such as `1e999` is refused by the parser).
- A name given twice in one map is refused, where a map type would silently keep the last.
- The serde code does not depend on JSON, so the episode format (MessagePack) holds the same type in
  its header.

## Rules

- A pair of name and conditions occurs once in `values`. The order of the names in the file does not
  matter, and no `conditions` and an empty map are the same point.
- A file with a `question` needs `rapier`: the key `physics` is always required, and `not_used` is
  for numbers that no Rapier world took part in, such as the bench of the bridge with a stand-in
  environment.
- NaN and infinity are rejected everywhere, also written in the text.
- Unknown keys are rejected at every level, inside `physics` and its variants too, and so is text
  after the value.

## Rejections

A file is refused, and the problem names the key, when it has:

- an unknown key at any level, or text after the value;
- a `commit` that is not 40 lower-case hex digits;
- an empty `command`, `machine.os`, `machine.arch`, `machine.cpu`, `name` or `unit`;
- no `values`, or `machine.cores` of 0;
- the same name and conditions twice, also with the conditions in another order or without
  conditions;
- a condition given twice, with an empty name, with a value that is neither text nor number, or with
  a number that is not finite;
- a `value` that is not finite;
- `not_used` without a reason, or together with a `question`;
- no `physics` key;
- `steps_per_second` or `solver_iterations` of 0, an empty `rapier_version`, features that are not
  sorted or are listed twice, or a gravity that is not finite.

Validation reports every broken rule at once; a parse error stops at the first.
