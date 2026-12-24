# Clip format

A clip holds the motion of a skeleton at a fixed rate: where its root is and how it is turned in
the world, and the rotation of every other joint relative to its parent, frame by frame. It also
holds where it came from and under which licence.

- **File name:** `<name>.clip.json`, text in JSON.
- **Example:** [`examples/step.clip.json`](examples/step.clip.json), a synthetic cycle for the doll
  of the body example. It is not captured motion.
- **Code:** `motion_formats::clip` has `load`, `save` (compact JSON), `validate` and
  `check_with_body`; `Clip::frames` and `Clip::duration` read the length.
- **Version:** 1. A file of another version is refused; there is no migration.

Optional keys may be left out of the file and are written only when set.

## Keys

The top level and the keys that every format has:

| Key | Content |
|---|---|
| `format` | always `"clip"` |
| `version` | always `1` |
| `name` | the clip's name, not empty |
| `source` | where the clip comes from |
| `rate` | frames per second, above 0 |
| `body?` | the name of the body the clip was retargeted to; left out for a raw clip |
| `cyclic` | whether the last frame leads back to the first |
| `skeleton` | the bones, each listed after its parent |
| `root` | the motion of the root bone in the world |
| `joints` | the rotations of the other bones |

The source:

| Key | Content |
|---|---|
| `title` | a title of the original, not empty |
| `url` | the address of the original, not empty |
| `licence` | the licence id as in `data/LICENSES.md`, SPDX where one exists, not empty |
| `file?` | the original file, relative to `data/`: a plain relative path without `..` |

One bone of the skeleton:

| Key | Content |
|---|---|
| `name` | the bone's name, unique within the skeleton |
| `parent?` | the name of the bone it hangs on; left out for the root, which every skeleton has once |
| `offset` | from the parent in the skeleton's rest pose, m; for the root, its place from the origin |

The root's track and one joint's track:

| Key | Content |
|---|---|
| `positions` | the root's position per frame, m |
| `rotations` | a quaternion `[x, y, z, w]` per frame of length 1 within 1e-3: in the world for the root, relative to the parent for a joint |
| `joint` | the name of a bone of the skeleton that is not its root |

## Rules

- Metres, seconds, radians. Y is up and a character faces +Z. Quaternions are `[x, y, z, w]`.
  NaN and infinity are rejected everywhere.
- All rotations are relative to the rest pose of the clip's own skeleton. Mapping them to a body is
  retargeting.
- Frame `k` is at `k / rate` seconds. A clip lasts `(frames - 1) / rate` seconds, and has at least 2
  frames. The number of frames is the number of `positions`; the `rotations` of the root and of
  every track have as many entries.
- A skeleton joint without a track keeps the identity. The root's rotation is in `root`, so it has
  no track.
- **A cyclic clip ends with a closing frame:** its last frame is the first frame of the next cycle,
  with the same joint rotations, root height and tilt, but moved on and turned by one cycle. So the
  way covered per cycle is in the file. Two rotations are the same when the vector part of
  `inverse(a) · b`, both scaled to length 1, is at most 1e-3 long, so `q` and `-q` are the same. The
  height is the same within 1 mm. The tilt is right when the x and z parts of
  `last · inverse(first)` of the root are at most 1e-3 long together; a turn about Y and a move on
  are free.
- A clip with `cyclic` set to false has no closing rule.

## A retargeted clip

A clip with `body` set is retargeted. `check_with_body(clip, body)` checks that it fits the body:

- `body` is the body's name.
- The bones are the body's parts: no bone that is no part, and a bone for every part.
- The root is the part with the role `Pelvis`, and every other bone has the part's parent part of
  the body as its parent.
- The place of a part is the anchor of the joint to its parent, for the pelvis its centre. A bone's
  `offset` is its part's place minus its parent's place, and for the pelvis its centre. It must
  match the body within 1 mm, so a clip made for longer legs is refused.
- `root.positions` is the centre of the pelvis, and the rotations are the joint rotations `r` of
  the body page, as they are.

Scenes, motors and metrics take only retargeted clips. Whether a licence is allowed is decided by
`motion fetch-clips`, not here.

## Rejections

A file is refused, and the problem names the key, when it has:

- an unknown key, at any level, or text after the value;
- a track whose joint is not in the skeleton, is the skeleton's root, or comes twice;
- a skeleton without a root, with a second root, with a parent that names no bone, or with a bone
  listed before its parent (also a bone that is its own parent), or a duplicate or empty name;
- a root whose positions and rotations differ in length, or a track whose length is not the root's;
- fewer than 2 frames;
- a rotation that is not of length 1, or any number that is not finite;
- an empty name, title, URL, licence or body name, or a `file` that is not a plain relative path;
- a rate that is not positive;
- a cyclic clip whose last frame does not close the cycle: a joint rotation, the root's height or
  the root's tilt that differs from the first frame's beyond the tolerance.

`check_with_body` also refuses a clip with no `body` or another one, a bone that is no part of the
body, a part without a bone, a root that is not the pelvis, a wrong parent, and an offset more than
1 mm off.

Validation reports every broken rule at once; a parse error stops at the first. A rule that would
only repeat another broken one is left out: a track is not compared with a root that disagrees
with itself, and the closing frame is not checked where a rotation is no rotation.
