# motion-policy

Plays the policies that the Python trainer stores, with `tract`. It depends on `motion-formats` and
`tract-onnx`, not on Rapier or Python.

`Policy::load(folder, expected_layout, world)` reads a checkpoint folder (`layout.json`,
`policy.onnx`, and `physics.json` when there was a Rapier world). It refuses, in this order: a
missing or invalid layout; a layout other than the expected one; physics settings that differ
(naming every key), are missing where a world is given, or are present where none is; a file that
is no usable network; a network whose input or output size is not the layout's.

`Policy::act(observations)` takes the numbers of one or more characters, row after row, and gives
the actions, row after row, in -1 to 1. A length that is no whole number of rows, or a number that
is not finite (in or out), is an error. An empty slice gives no actions.

`act` does not map to units: `scale_action` of `motion-env` (P05) turns -1..1 into the units of
the layout.
