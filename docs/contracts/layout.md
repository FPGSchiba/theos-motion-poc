# Observation and action layout

A layout describes every input and output of a policy by name, size and unit, so that the trainer,
the exporter and the player agree on what each number means. It is exported to JSON, and a layout
that changes needs a new version: a test fails until it has one.

- **File name:** `<name>.layout.json` for a file of your own; the exported files are
  `layouts/<name>.v<layout_version>.json`, below.
- **Example:** [`examples/reach.layout.json`](examples/reach.layout.json), two observations and one
  action. Its descriptions say it is synthetic.
- **Code:** `motion_formats::layout` has `load`, `save` (indented JSON), `validate`,
  `check_exported` and `export`. `Layout` has `file_name`, `observation_offsets`, `action_offsets`,
  `observation_size` and `action_size`.
- **Version:** 1. A file of another version is refused; there is no migration. `version` is that of
  the file format; `layout_version` is that of the layout.

## Keys

The top level and the keys that every format has:

| Key | Content |
|---|---|
| `format` | always `"layout"` |
| `version` | always `1` |
| `name` | the layout's name, for example `standing`: not empty, only `a-z`, `0-9`, `-` and `_`, because it becomes a file name |
| `layout_version` | the version of this layout, from 1 |
| `observations` | the terms of the observation vector, at least one |
| `actions` | the terms of the action vector, at least one |

One term of `observations`:

| Key | Content |
|---|---|
| `name` | the term's name, unique among the observations |
| `size` | how many numbers it takes, above 0, equal to the number of components |
| `unit` | one of the units below |
| `components` | a name for each number, unique within the term |
| `description` | what the term is, not empty |

A term of `actions` has the same keys and two more:

| Key | Content |
|---|---|
| `low` | for each component, the value the policy's output -1 maps to |
| `high` | for each component, the value the output 1 maps to; `low` is below `high`, both finite |

The units are `m`, `rad`, `m/s`, `rad/s`, `N`, `N·m`, `kg`, `s` and `1` (no unit). Any other text,
an angle in degrees included, is refused.

## Meaning

- Terms follow each other without gaps, in file order. The offset of a term is the sum of the sizes
  before it. The crate computes it (`observation_offsets`, `action_offsets`); the file does not
  store it. Sizes come from a file, so sums saturate and a size never decides how much memory is
  used.
- Observations are listed as they are before normalisation, which belongs to the trainer.
- Actions are in their unit, after scaling: the policy's bounded output from -1 to 1 maps linearly
  to `low` to `high`. The `description` of an action says what the number is relative to, for
  example an offset from the clip's angle or an angle from the rest pose.

## Rejected

Each is reported with the path of the key, as `observations[1].size`:

- a `name` that is empty or has a character other than `a-z`, `0-9`, `-`, `_` (`../x`, `A`);
- a `layout_version` of 0;
- no observation, or no action;
- a `size` of 0, or different from the number of components;
- an empty `description`;
- a duplicate or empty term name, and a duplicate or empty component name within a term;
- `low` or `high` with another length than the components, a number that is not finite, or
  `low` not below `high` (reported at `actions[i].low[j]`);
- a unit that is not in the list, an unknown key, a missing key.

## Changing a layout

Each task keeps its exported layouts in `layouts/` at the repo root, as
`layouts/<name>.v<layout_version>.json`, all versions side by side. `layouts/` is not a protected
path: layouts belong to the phases that own the tasks. P01 ships no real layout.

- `check_exported(layout, folder)` fails when the file of the layout's name and version is missing
  (`Missing`) or differs in any key (`Differs`). Its message says to raise `layout_version` and
  export again. A file that does not load is a `Format` error. Every layout has a test that calls
  it.
- `export(layout, folder)` creates the folder and writes the file. A file with the same content is
  left alone and is not an error. A file with other content is never overwritten: `export` returns
  `Differs`. If writing fails, the new file is removed again.

So a changed layout fails its test, and the only way to green is a new version next to the old one.
Someone who edits an old file by hand can still get past the check; the diff shows that, and it is
left to the reviews.
