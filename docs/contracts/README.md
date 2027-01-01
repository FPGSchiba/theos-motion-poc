# Contracts

The seven file formats that the phases share. Each has a page here with its keys, units, rules and
rejections, a synthetic example that its validator accepts, and one module of the crate
`motion-formats` (`crates/motion-formats/`) with its types, its validator, and reading and writing.
The pages explain and the code decides; a difference between them is a bug.

| Format | Page | Example | Module | File |
|---|---|---|---|---|
| `body` | [`body.md`](body.md) | [`doll.body.ron`](examples/doll.body.ron) | `motion_formats::body` | RON, by hand |
| `clip` | [`clip.md`](clip.md) | [`step.clip.json`](examples/step.clip.json) | `motion_formats::clip` | JSON |
| `layout` | [`layout.md`](layout.md) | [`reach.layout.json`](examples/reach.layout.json) | `motion_formats::layout` | JSON |
| `episode` | [`episode.md`](episode.md) | [`fall.episode.msgpack`](examples/fall.episode.msgpack) | `motion_formats::episode` | MessagePack |
| `strikes` | [`strikes.md`](strikes.md) | [`punch.strikes.json`](examples/punch.strikes.json) | `motion_formats::strike` | JSON |
| `scene` | [`scene.md`](scene.md) | [`bumps.scene.ron`](examples/bumps.scene.ron) | `motion_formats::scene` | RON, by hand |
| `results` | [`results.md`](results.md) | [`sweep.results.json`](examples/sweep.results.json) | `motion_formats::results` | JSON |

The physics settings are no file of their own; results and episodes hold them, and
[`results.md`](results.md) describes them.

## Conventions

- **Units:** metres, kilograms, seconds, radians, newtons.
- **Axes:** Y is up, a character faces +Z, and the axes are right-handed.
- **Quaternions** are `[x, y, z, w]`, of length 1 within 1e-3.
- **Names** (parts, joints, terms, measures) are not empty and are unique within their list. In
  results a measure may repeat with other conditions.
- **Time** is counted in physics steps wherever it must be exact. Step `n` covers the time from
  `n·dt` to `(n+1)·dt`; the first step is 0.
- **What a step stands for:** everything measured in step `n` belongs to its end, the time
  `(n+1)·dt`: body states, a strike's peak, and the clip pose they are compared with. A motor target
  that follows a clip is the clip at that same time, the pose the step should reach.
- At episode time `t` a clip is played at `from + (t - start_step·dt)`, or as its `hold` says
  ([`scene.md`](scene.md)).

## Loading, versions, errors

- Every file has the keys `format` and `version`, an integer: 3 for scenes (2 is read too), 1 for all other formats. Their place in
  the file does not matter. In an episode they are in the header. The loader reads these two before
  the rest, so a file of another version is refused as such and not for a key it does not know.
- A wrong format or an unknown version is refused. There is no migration. **Two exceptions to one
  version per format:** results, whose validator goes on accepting every version it ever had,
  because results are committed and may come from long runs; and scenes, which read version 2
  and 3 and write version 3. A scene of version 2 means the same in version 3, since the one new
  key, `hold`, is optional, and the recordings of earlier phases, with their scenes and hashes,
  stay readable. The episode format stays at version 1, and an episode may hold a scene of
  either version. A scene of version 1 is refused.
- Unknown keys are refused at every level, inside enum variants too. So is text after the value.
- Loading always validates, and so does saving. `validate` is for values built in code.
- `FormatError` says what was wrong. A broken rule is a `Problem` with a path such as
  `parts[3].mass` and a message. Validation reports every broken rule at once; parsing stops at the
  first error. A missing key is reported with the path of its parent and the name of the key.
- NaN and infinity are refused everywhere but in an episode's steps and start state.
- Optional keys, marked `?` on the pages, may be left out and are written only when set, in RON
  without `Some`. A vector in RON is `(x, y, z)`.
- A byte order mark and the line ends of Windows are accepted.

## Joint rotations and angles

`motion_formats::angles` has `joint_angles` and the way back, `rotation_from_angles`. Every phase
uses these two and no version of its own; [`body.md`](body.md) has the formulas.

- **Rest pose:** every part's axes are the world's axes, so no format has a rest rotation. The rest
  pose is also the zero of every motor.
- **Joint rotation:** inverse(parent rotation) · child rotation, the identity in the rest pose. The
  joint's optional `frame` turns its axes, not the zero.
- **Angle about axis `i`:** `2·asin(q_i)` of the joint's rotation `q` in its frame, with `w ≥ 0`.
  This is what a Rapier 0.36.1 motor compares with its target. It is not an Euler angle; for a joint
  with one axis it is the plain hinge angle.
- **A rotation the joint cannot reach** is first replaced by one it can: the parts on locked axes
  become 0 and the rest is scaled back to length 1; if nothing is left, it is the identity.
  `angles::reachable_rotation` gives that rotation.
- **Where the parts are:** `motion_formats::kinematics::part_poses` gives the position and rotation of
  every part from the pelvis and the joint rotations. Every phase uses it and no version of its own
  ([decision 0008](../decisions/0008-one-sampler-and-no-pose-past-the-end.md)).
- **Range:** a ball joint's motors work well while its total rotation from the rest pose stays well
  below 180°, so a rest pose sits near the middle of each ball joint's range.
- **Limits** are measured by Rapier as `2·atan2(q_i, w)`. Both measures agree for one axis and
  differ when several axes are bent.
- **Target angular velocities** are the components of the child's angular velocity relative to the
  parent, in the joint frame on the parent's side, in rad/s.

## Changing a contract

A change raises the `version` of the format and changes page, code and example in one pull request
of its own. That pull request waits for Jann: this folder and `crates/motion-formats/**` are
protected paths (`docs/gate.md` §5). The sessions that use the contract are told when it opens and
when it merges (`CLAUDE.md`, "Parallel sessions"). A new version of the results format keeps the old
type, physics settings included, as it was.
