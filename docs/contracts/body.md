# Body format

The body file describes a doll: its parts, the shapes and masses of the parts, the joints that
join them into one tree, and the limits and motors of every joint axis. Phases read it to build
the doll in Rapier, to retarget clips and to name the inputs and outputs of a policy.

- **File name:** `<name>.body.ron`, text in RON. Written by hand.
- **Example:** [`examples/doll.body.ron`](examples/doll.body.ron), a synthetic doll for tests.
- **Code:** `motion_formats::body` has `load`, `save` and `validate`; `motion_formats::angles` has
  the joint angles of the section below; `motion_formats::kinematics` has `part_poses`, the position
  and rotation of every part from the pelvis and the joint rotations.
- **Version:** 1. A file of another version is refused; there is no migration.

Optional keys may be left out. In RON they are written without `Some`, a vector is `(x, y, z)`, and
a file may start with `Body(` or with `(`.

## Keys

The top level and the keys that every format has:

| Key | Content |
|---|---|
| `format` | always `"body"` |
| `version` | always `1` |
| `name` | the body's name, not empty |
| `parts` | the list of parts, in the order that every other format uses |
| `no_contact?` | pairs of part names that never touch each other |
| `joints` | the list of joints |

One part:

| Key | Content |
|---|---|
| `name` | the part's name, unique among the parts |
| `shape` | `Capsule`, `Box` or `Ball`, centred on the part |
| `mass` | kg, above 0; spread evenly over the shape, so `position` is the centre of mass |
| `position` | the centre of the part in the rest pose, m |
| `friction` | 0 or more; per part and per ground, and a contact has the mean of the two sides, as in Rapier |
| `roles?` | any of `Pelvis`, `Chest`, `Head`, `Foot`, `Striker` |

The keys inside a shape:

| Key | Content |
|---|---|
| `axis` | `Capsule` only: the axis it lies along, `X`, `Y` or `Z` |
| `half_length` | `Capsule` only: half the length of the straight part, m, above 0 |
| `radius` | `Capsule` and `Ball`: m, above 0 |
| `half_extents` | `Box` only: half the size along `x`, `y`, `z`, m, each above 0 |

The shapes and the other words that are values and not keys:

| Variant | Content |
|---|---|
| `Capsule` | a capsule with `axis`, `half_length` and `radius` |
| `Box` | a box with `half_extents` |
| `Ball` | a ball with `radius` |
| `Pelvis` | the root of the body; exactly one part has this role |
| `Chest` | the upper body |
| `Head` | the head |
| `Foot` | a part that stands on the ground |
| `Striker` | a part that strikes |
| `X` | the x axis |
| `Y` | the y axis, up |
| `Z` | the z axis, forward |

One joint:

| Key | Content |
|---|---|
| `name` | the joint's name, unique among the joints |
| `parent` | the name of the part nearer the pelvis |
| `child` | the name of the part further away |
| `anchor` | the point of the joint in the rest pose, m |
| `frame?` | a quaternion `(x, y, z, w)` of length 1 within 1e-3 that turns the joint's axes; the identity when left out |
| `axes` | the axes the joint turns about, at least one |

One axis of a joint:

| Key | Content |
|---|---|
| `axis` | `X`, `Y` or `Z`, in the frame of the joint; each at most once per joint |
| `limits` | `(min: …, max: …)` in rad |
| `motor` | `(stiffness: …, damping: …, max_torque: …)` |

The keys of `limits` and `motor`:

| Key | Content |
|---|---|
| `min` | the lower end, at least -π |
| `max` | the upper end, at most π and above `min` |
| `stiffness` | N·m/rad, 0 or more |
| `damping` | N·m·s/rad, 0 or more |
| `max_torque` | N·m, 0 or more |

## Rules

- Metres, kilograms, seconds, radians, newtons. Y is up and a character faces +Z. Quaternions are
  `[x, y, z, w]`. NaN and infinity are rejected everywhere.
- The rest pose stands on the ground plane `y = 0`. In the rest pose every part's axes are the
  world's axes, so a shape may lie along any axis and no format needs a rest rotation.
- An axis that is not listed is locked. All joint translations are locked.
- Two parts that share a joint never collide. All other pairs of parts do, unless `no_contact`
  lists them.
- Limits of exactly (-π, π) mean "no limit": Rapier switches a limit off over a full turn.
- Motor units are those of Rapier's `ForceBased` model.
- The order of parts and of joint axes is the order in every other format: "part 3" is
  `parts[3]`, and the axis list is every axis of `joints[0]`, then of `joints[1]`, and so on.
- Names are not empty and unique within their list.

## Joint angles

The angle of a joint about an axis is the measure of a Rapier 0.36.1 motor, so a target written in
it needs no conversion. It is not an Euler angle.

- The joint's rotation is `r` = inverse(parent rotation) · child rotation; in the rest pose it is
  the identity. Seen from the frame `f` it is `q` = inverse(f) · r · f, with the sign that makes
  `w ≥ 0`.
- The angle about axis `i` is `2·asin(q_i)`, with `q_i` the x, y or z part of `q`, clamped to
  [-1, 1].
- A rotation the joint cannot reach is first replaced by one it can: the parts of `q` on locked
  axes become 0 and the rest is scaled back to length 1, or it is the identity when nothing is left.
  A rotation of length 0 counts as the identity. `reachable_rotation` gives the replacement as `r`.
- **A failed simulation stays visible.** When any part of the rotation given to `joint_angles` is
  NaN or infinite, every angle of the joint is NaN; `reachable_rotation` then gives four NaN and
  `part_poses` NaN for the part and all parts below it. When an angle given to `rotation_from_angles`
  that belongs to one of the joint's axes is NaN or infinite, the quaternion is four NaN. Angles
  beyond the joint's axes are ignored, also when they are not finite.
- `rotation_from_angles` sets `q_i = sin(angle_i / 2)` and `w = sqrt(1 - Σ q_i²)`. When the sum of
  squares exceeds 1 it scales the parts to length 1; such targets belong to no rotation, so the
  angles that come back are not the ones given.
- The target angular velocity of an axis is the component of the child's angular velocity relative
  to the parent, in the joint frame on the parent's side, in rad/s.

**Limits and motors measure angles differently.** Rapier measures a limit as `2·atan2(q_i, w)` and
a motor's angle as `2·asin(q_i)`. For one axis they agree. For two or three axes they differ when
several axes are bent.

**Motors work well only below a total turn of 180°.** At 180° the `w` of `q` reaches 0 and the sign
flips. Two axes at 90° each are already 180°. A joint held beyond that can go to a wrong pose after
a push, and comes back to the near side. `frame` does not help: it turns the axes, not the zero.
A rest pose therefore sits near the middle of each ball joint's range; arms out to the sides are
90° from both hanging and overhead.

## Rejections

A file is refused, and the problem names the key, when it has:

- an unknown key, at any level, also inside a shape; or text after the value;
- a joint that names a missing part, or that joins a part to itself;
- a mass or a size that is not positive, or any number that is not finite;
- negative friction, stiffness, damping or torque;
- a limit outside ±π (the ends count as inside), or `min` not below `max`;
- a `frame` whose length is not 1 within 1e-3;
- a joint without axes, or with one axis twice;
- a part with two parent joints;
- a `no_contact` pair with a missing part, with the same part twice, or listed twice in either
  order;
- parts that do not form one tree, whether by a cycle or by two trees;
- not exactly one `Pelvis`, or a `Pelvis` that is not the root of the tree;
- a duplicate or an empty name.

Validation reports every broken rule at once; a parse error stops at the first.
