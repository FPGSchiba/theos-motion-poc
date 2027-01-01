# Episode format

An episode file holds one episode: the body and scene as simulated, then what happened in every
physics step, then how it ended. Recordings, metrics, the viewer and the evaluation all read it.

- **File name:** `<name>.episode.msgpack`, binary (`MessagePack`). Git treats it as binary
  (`*.msgpack -text`). Episodes are not committed, except the example.
- **Example:** [`examples/fall.episode.msgpack`](examples/fall.episode.msgpack), a synthetic episode
  of three steps with the example doll and scene. It is made of constants only, so its bytes are the
  same on every machine; a test compares the file with the value that writes it.
- **Code:** `motion_formats::episode` has `EpisodeWriter` and `EpisodeReader`, the record types
  (`Header`, `Step`, `End`, …) and `Header::validate`.
- **Version:** 1. A file of another version is refused. There is no migration. The body and the scene
  in the header have versions of their own: an episode whose scene is of version 2 or 3 is read, and
  one whose scene is of version 1 or 4 is refused with the version of its scene.
- **Not compressed.** A 30 s episode has about 5 MB, and a reader that streams stays simple.

## The stream

The file is a stream of `MessagePack` values, one after the other. Each is a map with one key, its
kind, and the content under it, as a map with the names of its fields:

| Record | Where | Content |
|---|---|---|
| `header` | first, once | everything to replay the episode alone |
| `step` | once per physics step, in order | what happened in the step |
| `end` | last, once | how many steps there were and why it ended |

Steps are appended while the episode runs, so a crash leaves a file that holds the header and the
steps so far. Nothing may follow `end`: not a byte, not a second episode.

## Keys

The `header`:

| Key | Content |
|---|---|
| `format` | always `"episode"` |
| `version` | always `1` |
| `body` | the body, whole, as simulated: after any randomisation, so the masses are those that moved; the keys are those of [`body.md`](body.md) |
| `scene` | the scene, whole, with every shove; the keys are those of [`scene.md`](scene.md) |
| `clips` | one entry for each clip of the scene, in its order |
| `controller` | what drove the motors, such as a policy file and its hash; not empty |
| `conditions?` | what tells this episode from others of a sweep, such as `control_delay_steps`; as in [`results.md`](results.md) |
| `physics` | the physics settings the episode ran with; the keys are those of [`results.md`](results.md) |
| `commit` | the full git commit of the code that ran it: 40 lower-case hex digits |
| `rewards` | the names of the reward terms, not empty and each once |
| `start` | the state of every part, in body order, before step 0 |

A clip of `clips`: the file itself is not in the stream. The caller computes the hash, and the clip
with that hash is the one more file the error against a clip needs.

| Key | Content |
|---|---|
| `sha256` | the SHA-256 of the clip file: 64 lower-case hex digits |

The state of a part, in the world, in `start` and in `parts`:

| Key | Content |
|---|---|
| `position` | the centre, `[x, y, z]` in m |
| `rotation` | `[x, y, z, w]`; not checked for length 1, since a failed simulation holds anything |
| `velocity` | the velocity of the centre, in m/s |
| `angular_velocity` | in rad/s |

A `step`:

| Key | Content |
|---|---|
| `step` | its number: 0 for the first, then 1, 2, … |
| `parts` | the state of every part, in body order, at the **end** of the step |
| `targets` | one for each axis of the body, in the order of its axis list, as used **during** the step |
| `helper` | the force and torque the helper applied to the pelvis during the step; zeros without a helper |
| `contacts` | the contacts with an impulse above 0; a contact between two parts appears once, with the lower index as `part` |
| `rewards` | one number for each name of the header, as added to the return |

A target (the angle and velocity of one axis), the helper and a contact:

| Key | Content |
|---|---|
| `angle` | the target angle, in rad |
| `velocity` | the target velocity, in rad/s |
| `force` | the helper's force in the world, in N |
| `torque` | the helper's torque in the world, in N·m |
| `part` | the index of the part in body order; between two parts, the lower index |
| `other` | what `part` touches: `Ground` or `Part(index)` |
| `point` | the point of contact in the world, in m |
| `normal` | the normal, from `other` to `part` |
| `impulse` | the impulse along the normal over the step, in N·s |

The words that are values and not keys, as the parser names them:

| Variant | Content |
|---|---|
| `Ground` | the ground; a contact with it has no index |
| `Part` | a part of the body, as `{"Part": 4}` |

The `end`:

| Key | Content |
|---|---|
| `steps` | how many steps the stream holds |
| `reason` | `Finished` (the scene's duration was over), `Fell` or `Stopped` |

## Contacts and the seed

Rapier merges contacts by default, and the impulses then sit in `solver_manifolds()`, not in
`manifolds()`: reading the wrong one gives impulses of 0 and so no contacts at all. The seed of the
episode is the scene's (`scene.seed`).

## What a step stands for

Everything measured in step `n` belongs to its **end**, the time `(n+1)·dt`: the states in `parts`,
a contact's impulse (summed over the step) and the clip pose they are compared with. A motor target
that follows a clip is the clip at that same time, the pose the step should reach. `start` is the
state before step 0, at time 0. The first step is 0.

## Without loss

Every float comes back with the bits it was written with: NaN (with its payload), infinities, -0.0
and subnormal numbers too. NaN is allowed in `start` and in the steps, where a failed simulation
holds it, and nowhere else: body, scene, physics and conditions must be finite, as in their own
formats.

## A file cut off

A crash leaves a file without its `end`. The reader returns every whole step and then the error
`Incomplete { steps }` with their number. This holds for a cut at any byte, also exactly between two
records, inside the header and for a file of 0 bytes; none of them is ever taken for a complete
episode. `end()` of the reader is `Some` only once the whole stream was read and was right, and the
iterator ends after the first error of any kind. Another failure of the source is `Io`, never
`Incomplete`; a real parse error is `Parse`, also at the end of a stream.

A length in a damaged file that is far larger than the file allocates nothing of that size.

## Writing and reading

- `EpisodeWriter::new(write, &header)` checks and writes the header; `step(&step)` checks and writes
  a step; `finish(reason)` writes `end`, flushes and gives the writer back. A step the writer
  refuses is not written at all and the writer stays usable. The writer takes any `std::io::Write`
  and flushes only in `finish`: **pass a buffered writer** (`BufWriter<File>`) for a file. When
  writing or flushing fails, a record may be half written: the writer is then failed for good, and
  `step` and `finish` return `Io` from then on, so a stream that cannot be read is never reported as
  written.
- `EpisodeReader::new(read)` reads and checks the header; the reader is an iterator of
  `Result<Step, FormatError>`, and `header()` and `end()` give the rest. It takes any
  `std::io::Read` and reads no byte more than the records it returns, and one byte after `end` to
  see that nothing follows. It reads the first record twice, once for `format` and `version` alone,
  so that a header of version 2 with keys of its own says "version 2 is not supported" and not
  "unknown key". **Pass a `BufReader<File>`**: a plain `File` is about 30 times slower, because the
  reader asks for few bytes at a time.
- The writer and the reader check by the same rules. The writer writes **maps with the names of the
  fields** and never arrays, so that a reader can refuse an unknown key; every other writer must do
  the same. The reader refuses a `header` whose content is an array, but not arrays elsewhere (the
  header's parts, a step, the `end`): there the fields are read in the order the writer writes them,
  so swapped fields go unnoticed. Nesting deeper than 64 levels is refused, so a hostile file cannot
  exhaust the stack.

## Paths of problems

A rule of the header names its place behind `header.`: `header.body.parts[0].mass`,
`header.clips[1].sha256`, `header.start`. A rule of a step names the step, counted from 0:
`step[3].parts`, `step[3].contacts[0].part`, `step[3].step`; so does a parse error inside it,
`step[3].parts[0].position`, and an unknown key, `step[3].extra`. The end is `end.steps`. Writer and
reader use the same paths. Messages are fixed text of ours.

## Rejections

A stream is refused, and the problem names the place, when:

- it does not start with a header, or holds a second header or a record of another kind;
- it is empty or ends before `end` (`Incomplete`), including inside the header;
- the header is of another format or of another version than 1;
- the body is invalid, the scene is invalid, or a shove names a part the body does not have;
- `clips` has not one hash for each clip of the scene, or a hash is not 64 lower-case hex digits;
- `controller` is empty, or `commit` is not 40 lower-case hex digits;
- `rewards` has an empty name or a name twice, or a float outside `start` and the steps is not
  finite;
- `start`, `parts`, `targets` or `rewards` of a step has the wrong length;
- a contact names a part, as `part` or as `other`, that does not exist;
- the step numbers do not count up from 0;
- `end` counts the wrong number of steps;
- a byte, a second episode or anything else follows `end`;
- there is an unknown key at any level, or a value of the wrong type.

Validation of a header reports every broken rule at once; reading a stream stops at the first
error.
