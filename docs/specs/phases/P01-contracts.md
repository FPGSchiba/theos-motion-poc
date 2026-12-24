# P01 · Contracts — phase spec

Status: accepted when Jann merges this file · 24 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P01
Decision: `docs/decisions/0006-formats-crate-and-messagepack-episodes.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming, or a proposal he confirmed there.
**(call)** is a choice of this spec that he has not discussed; correct it in the review.

## 1. Goal

The seven formats that P02 to P07 share, as Rust types with validators, a page per format in
`docs/contracts/`, and an example file each. With them the six phases of wave 1 can be built in
parallel and still fit together.

**Not in this phase:** physics, learning, importers, metrics, viewers, a Python package, the real
human body (`bodies/human.body.ron`, P02), and the layouts of real tasks (P05, P09, P10, P12).

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-01 Contracts**
- MP-01.1 Body file: a versioned RON format for a doll (parts, shapes, masses, joints, axes, limits,
  motor gains, roles such as foot or striker). A validator rejects a file with an unknown key, a
  joint that names a missing part, a non-positive mass or a limit outside ±π, and names the key.
- MP-01.2 Clip: a versioned format for joint rotations and root motion over time at a fixed rate,
  with its source and licence id. A validator rejects a clip whose joints are not in its skeleton.
- MP-01.3 Observation and action layout: a versioned description of every input and output of a
  policy, by name, size and units, exported as JSON. A test fails when the layout changes without a
  new version.
- MP-01.4 Episode record: a versioned format for one episode (per step: body states, motor targets,
  helper force, contacts, rewards), written and read back without loss.
- MP-01.5 Strike report: a versioned format for what a limb did at its speed peak (world velocity,
  velocity relative to the pelvis, change of momentum over a window, shoulder-to-tip direction,
  helper share at that moment, step).
- MP-01.6 Test scene: a versioned format for a fixed scene (body, ground, start pose, shove
  schedule, clip, seed, duration).
- MP-01.7 Results file: a versioned JSON format with the command, git commit, machine, Rapier
  version, physics settings and the measured values; `cargo xtask results-check` fails for a file in
  `docs/results/` that does not validate.
- MP-01.8 Every contract has an example file in `docs/contracts/examples/` that its validator
  accepts, and a test for each rejection it names.

## 3. State of the art

Checked on 24 Dec 2026. Probes ran on macOS (Apple silicon) with Rust 1.99.1.

| Part | Candidates | Finding | Choice |
|---|---|---|---|
| Body | MJCF, URDF, OpenUSD; [`mjcf-rs`](https://crates.io/crates/mjcf-rs) 0.36.1, [`urdf-rs`](https://crates.io/crates/urdf-rs) 0.10.1 | Rust parsers exist (looked up, not probed). MP-01.1 fixes RON, and the formats have no field for our roles | Own types, read by `ron` |
| RON | [`ron`](https://github.com/ron-rs/ron) 0.12.3 (MIT/Apache, Oct 2026); [`ron2`](https://github.com/ron-rs/ron2) 0.6.1; [`ron-schema`](https://crates.io/crates/ron-schema) 1.0.0 | Probed: `ron` names an unknown field and its line; with `serde_path_to_error` the path is exact (`parts[0].colour`). It accepts `NaN` and `inf`, and trailing text unless `end()` is called. `ron-schema` has 67 recent downloads | `ron` + [`serde_path_to_error`](https://github.com/dtolnay/path-to-error) 0.1.20 |
| Rule checks | [`garde`](https://github.com/jprochazk/garde) 0.23.0, [`validator`](https://github.com/Keats/validator) 0.21.0 | Looked up. `garde` can check across fields with custom rules, but those we would write anyway (the tree, counts per step), and it names no rule we need beyond them | Own checks, one function per format |
| JSON Schema | [`schemars`](https://github.com/GREsau/schemars) 1.2.3 | Probed, works. Cannot express the cross-field rules; Python needs only the layout | Not used; one derive adds it later |
| Clip | [MimicKit](https://github.com/xbpeng/MimicKit) (pickle: `fps`, `loop_mode`, `frames`); [mjlab](https://mujocolab.github.io/mjlab/main/source/training/motion_imitation.html) (NPZ from CSV) | MimicKit's file has no version, source or licence, and pickle runs code when loaded. mjlab's NPZ is indexed by MuJoCo's body order. [ProtoMotions](https://github.com/NVlabs/ProtoMotions) has its own `.motion` files with full body states (looked up) | Own format in JSON |
| Layout | [Isaac Lab IO descriptors](https://isaac-sim.github.io/IsaacLab/v2.3.2/source/policy_deployment/01_io_descriptors/io_descriptors_101.html) (docs of 2.3.2) | Same idea: ordered terms with name, shape, units, joint names, exported from the running environment. The samples show no version. In `main` the module is deprecated, to be removed in 3.2, in favour of [LEAPP](https://github.com/nvidia-isaac/leapp), which exports the whole policy with its pre- and postprocessing (Apache-2.0, alpha). LEAPP belongs to P06's check | Named terms as in Isaac Lab, own JSON with a version |
| Episode | MessagePack ([`rmp-serde`](https://github.com/3Hren/msgpack-rust) 1.3.1), JSON lines, [`postcard`](https://github.com/jamesmunns/postcard), [MCAP](https://mcap.dev/) 0.26.0, Parquet, rerun `.rrd` | Table below. MCAP is a container whose messages we would still define. Parquet has its index at the end, so a crash loses the file. `.rrd` is stable enough: files of 0.23 and later [load in every newer version](https://rerun.io/docs/concepts/logging-and-ingestion/rrd-format). But it is a viewer's log: metrics and trainer would depend on rerun to read our fields, against MP-04.1 | MessagePack |

Probe: a synthetic episode of 1,800 steps (30 s) with 15 bodies, 32 targets and 2 contacts per step.
The table uses short field names; with the names of §6.4 and noisier data the peer
review measured 5.1 MB (2.1 MB with zstd) against 8.9 MB as JSON lines.

| Encoding | Size | With zstd | Write / read | NaN and infinity |
|---|---|---|---|---|
| MessagePack, named fields | 3.4 MB | 1.5 MB | 3 / 15 ms | kept, bit for bit |
| JSON lines | 6.9 MB | 2.0 MB | 29 / 56 ms | lost (`null`) |
| postcard | 2.1 MB | 1.3 MB | not measured | not probed; not self-describing |

**Are we rebuilding something that exists?** The containers and parsers are existing crates; only
the content of the formats is ours, because no format found has it. **Is the plan still the state of
the art?** Yes. The survey was repeated by an independent peer reviewer, who found nothing to adopt
instead.

## 4. Architecture

Jann chose on 24 Dec 2026.

**Where the formats are defined**

| Option | Trade-off |
|---|---|
| **A. One Rust crate; Python reads the exported layout JSON (chosen)** | Smallest, and easy to move into Theos-Engine; Python cannot validate the other formats |
| B. A plus generated JSON Schemas | Python and editors can check the structure but not the rules across fields; more files to keep in step |
| C. Schemas first, code generated for both languages | Even-handed, but a generator to keep and validators still by hand |

The crate is called `motion-formats` **(Jann)**.

**How episodes are stored:** MessagePack, one record per step **(Jann)**, over JSON lines (about 1.7
to 2 times the size, and it loses NaN, which is what a failed simulation contains) and MCAP
(container without a use here).

### 4.1 The crate

`crates/motion-formats`, a library. It depends on `serde`, `serde_json`, `ron`, `rmp-serde`,
`serde_path_to_error` and `thiserror`; never on Rapier, a maths crate or a viewer. Vectors are
`[f32; 3]`, quaternions `[f32; 4]`.

```text
src/lib.rs          re-exports
src/error.rs        FormatError, Problem
src/envelope.rs     reads `format` and `version` before anything else
src/text.rs         loading and saving RON and JSON
src/checks.rs       shared rules: finite, unit quaternion, unique names, …
src/angles.rs       joint angles from a rotation and back (§5.3)
src/ground.rs       the heights of a bumpy ground (§6.6)
src/physics.rs      PhysicsSettings, shared by episode and results
src/{body,clip,layout,episode,strike,scene,results}.rs   one format each, with its validator
```

A module that outgrows one job is split by the plan. Adding a format is one module and one line.

## 5. Rules for every format

### 5.1 Conventions

- Metres, kilograms, seconds, radians, newtons. Y is up, a character faces +Z **(Jann)**. The axes
  are right-handed.
- Quaternions are `[x, y, z, w]` **(Jann)**, of length 1 within 1e-3.
- Files written by hand are RON (body, scene); clip, layout, strike reports and results are JSON;
  episodes are MessagePack **(Jann)**.
- Names (parts, joints, terms, measures) are non-empty and unique within their list.
- Time is counted in physics steps wherever it must be exact **(call)**. Step `n` covers the time
  from `n·dt` to `(n+1)·dt`; the first step is 0.
- **What a step stands for (call).** Everything measured in step `n` belongs to its **end**, the
  time `(n+1)·dt`: body states, a strike's peak, and the clip pose they are compared with. A motor
  target that follows a clip is the clip at that same time, the pose the step should reach. One step
  is 16.7 ms, about the whole tolerance of R4, so no phase may choose this for itself.
- At episode time `t` a clip is played at `from + (t - start_step·dt)` (§6.6).

### 5.2 Loading, versions, errors

- Every file has the keys `format` (`"body"`, `"clip"`, `"layout"`, `"episode"`, `"strikes"`,
  `"scene"`, `"results"`) and `version`, an integer, 1 for all in this phase. Their place in the
  file does not matter. The loader reads these two before the rest, so a file of version 2 says
  "version 2 is not supported" and not "unknown key".
- A wrong format or an unknown version is rejected. There is no migration **(Jann)**.
- **Results are the exception to one version per format:** they are committed and may come from long
  runs, so their validator goes on accepting every version it ever had. A new version keeps the old
  type, physics settings included, as it was.
- Unknown keys are rejected at every level, inside enum variants too. So is text after the value.
- Loading always validates: `body::load(text) -> Result<Body, FormatError>`; `validate(&Body)`
  exists for values built in code, and saving validates too.
- `FormatError` has the variants wrong format, unsupported version, parse (path, line where the
  parser knows it, message) and invalid (a list of `Problem { path, message }`). A path looks like
  `parts[3].mass`. Validation reports every broken rule at once; parsing stops at the first error
  **(Jann)**.
- A missing key is reported with the path of its parent and the name of the key.
- NaN and infinity are rejected everywhere but in an episode's steps and start state **(Jann)**.
- Optional keys may be left out of a file; they are written only when set, in RON without `Some`
  (`implicit_some`). A vector in RON is `(x, y, z)`. The pages show both.

### 5.3 Joint rotations and angles

Three phases need the same answer to "what is a joint's angle", so it is part of the contract.

- **Rest pose:** every part's axes are the world's axes **(call)**. No format needs a rest rotation
  then, and a shape may lie along any axis. The price: the rest pose is also the zero of every
  motor, see the range below.
- **Joint rotation** `r` = inverse(parent rotation) · child rotation. In the rest pose it is the
  identity.
- **Joint frame** `f`: an optional rotation on the joint that turns its axes; the identity when left
  out. The joint's own rotation is `q` = inverse(f) · r · f, with the sign that makes `w ≥ 0`.
- **Angle about axis i** = `2·asin(q_i)`, with `q_i` the x, y or z part, clamped to [-1, 1]. This is
  what Rapier 0.36.1 compares with a motor's target in 3D (`motor_angular` in
  `joint_constraint_helper.rs`), so a target written in this measure needs no conversion. It is
  **not** an Euler angle. For a joint with one axis it is the plain hinge angle.
- **A rotation the joint cannot reach** (a retargeted elbow with some twist) is first replaced by
  one it can: the parts of `q` on locked axes become 0 and the rest is scaled back to length 1; if
  nothing is left, it is the identity.
- **Range:** a ball joint's motors work well while its **total** rotation from the rest pose stays
  well below 180°; there `w` reaches 0 and the sign flips. Two axes at 90° each are already 180°. In
  a probe a joint held at 110° or 130° went to a wrong pose after a push of 30° when its damping was
  low, and always came back up to 90°. `frame` does not help: it turns the axes, not the zero. So
  P02 chooses a rest pose near the middle of each ball joint's range; arms out to the sides (a
  T-pose) are 90° from both hanging and overhead.
- **Limits** are measured by Rapier as `2·atan2(q_i, w)`. Both measures agree for one axis; for
  joints with two or three axes they differ when several axes are bent. The page of the body format
  says so.
- `angles.rs` has `joint_angles(r, joint) -> angles` and the way back, `rotation_from_angles`, which
  sets `q_i = sin(angle_i / 2)`, `w = sqrt(1 - Σ q_i²)`, and scales the three parts to length 1 when
  their sum of squares exceeds 1. Such targets belong to no rotation, so there the way back does not
  return the angles it was given. P02, P03, P04 and P07 use these two and no version of their own.
- **Target angular velocities** are the components of the child's angular velocity relative to the
  parent, in the joint frame on the parent's side, in rad/s. This is the velocity of a Rapier motor.

## 6. The formats

Field lists are the contract; Rust names follow them. `?` marks an optional key.

### 6.1 Body (`*.body.ron`)

| Key | Content |
|---|---|
| `name` | the body's name |
| `parts[]` | `name`, `shape`, `mass` (kg), `position` (centre in the rest pose, m), `friction` (≥ 0), `roles?` |
| `shape` | `Capsule(axis: X/Y/Z, half_length, radius)`, `Box(half_extents)` or `Ball(radius)` |
| `roles` | any of `Pelvis`, `Chest`, `Head`, `Foot`, `Striker` |
| `no_contact?` | pairs of part names that never touch each other |
| `joints[]` | `name`, `parent`, `child` (part names), `anchor` (point in the rest pose, m), `frame?`, `axes[]` |
| `axes[]` | `axis: X/Y/Z`, `limits: (min, max)`, `motor: (stiffness, damping, max_torque)` |

- The shape is centred on the part, and the mass is spread evenly, so a part's position is its
  centre of mass. An axis that is not listed is locked. All joint translations are locked.
- The rest pose stands on the ground plane `y = 0`.
- Two parts that share a joint never collide. All other pairs of parts do, unless `no_contact` lists
  them **(call)**.
- Friction is per part and per ground; Rapier's default rule applies, so a contact has the **mean**
  of the two. P09's range of 0.4 to 1.2 has to be read with that in mind.
- Limits of exactly (-π, π) mean "no limit": Rapier switches a limit off over a full turn.
- Motor units: N·m/rad, N·m·s/rad, N·m (Rapier's `ForceBased` model).
- The order of parts and of joint axes in the file is the order in every other format: "part 3" is
  `parts[3]`; the **axis list** is every axis of `joints[0]`, then of `joints[1]`, and so on.

**Rejected:** an unknown key; a joint that names a missing part; a mass that is not positive; a
limit outside ±π (the ends count as inside) or `min ≥ max`; a size that is not positive; negative
friction, gain or torque; a joint without axes or with one twice; a joint from a part to itself; a
part with two parent joints; a `no_contact` pair with a missing part or twice the same; parts that
do not form one tree; not exactly one `Pelvis`, or a `Pelvis` that is not the root of the tree; a
duplicate name.

### 6.2 Clip (`*.clip.json`)

| Key | Content |
|---|---|
| `name` | the clip's name |
| `source` | `title`, `url`, `licence` (id as in `data/LICENSES.md`, SPDX where one exists), `file?` (the original, relative to `data/`) |
| `rate` | frames per second, > 0 |
| `body?` | the name of the body the clip was retargeted to; left out for a raw clip |
| `cyclic` | whether the last frame leads back to the first |
| `skeleton[]` | `name`, `parent?`, `offset` (from the parent in the skeleton's rest pose, m) |
| `root` | `positions[]` (m) and `rotations[]`, one per frame, in the world |
| `joints[]` | `joint` (a skeleton name) and `rotations[]`, one per frame, relative to the parent |

- All rotations are relative to the rest pose of the clip's **own** skeleton. Mapping them to a body
  is retargeting (P03).
- **A retargeted clip** (`body` is set) uses the body's part names as skeleton names, its root is
  the part with the role `Pelvis`, every parent is the parent part of the body, and `root.positions`
  is the centre of the pelvis. Its rotations are then the joint rotations `r` of §5.3 as they are. A
  part's place in the skeleton is the anchor of the joint to its parent, for the pelvis its centre,
  and the offsets must match the body within 1 mm; so a clip made for longer legs is refused.
  `clip::check_with_body(&Clip, &Body)` checks all this **(call)**. Scenes, motors and metrics take
  only retargeted clips; raw ones stay inside P03.
- Frame `k` is at `k / rate` seconds. A clip lasts `(frames - 1) / rate` seconds.
- **A cyclic clip ends with a closing frame (call):** its last frame is the first frame of the next
  cycle, with the same joint rotations, root height and tilt, but moved on and turned by one cycle.
  So the way covered per cycle is in the file, and the sampler (MP-03.3) guesses nothing.
- A skeleton joint without a track keeps the identity.

**Rejected:** a track whose joint is not in the skeleton, or is the skeleton's root (its rotation is
in `root`); two tracks for one joint; a skeleton that is not one tree, or lists a joint before its
parent; tracks of different length; fewer than 2 frames; a rotation that is not of length 1; an
empty title, URL or licence; a rate that is not positive; a cyclic clip whose last frame does not
close the cycle (rotations within 1e-3, height within 1 mm); with the body, a clip that breaks one
of the rules for a retargeted clip.

Whether a licence is **allowed** is not decided here but in `motion fetch-clips` (MP-03.4).

### 6.3 Observation and action layout (`*.layout.json`)

| Key | Content |
|---|---|
| `name` | the layout's name, for example `standing` |
| `layout_version` | version of this layout, from 1; `version` is that of the file format |
| `observations[]` | `name`, `size`, `unit`, `components` (a name per number), `description` |
| `actions[]` | the same, and `low`, `high` (one number each per component) |

- Terms follow each other without gaps, in file order; a term's offset is the sum of the sizes
  before it, computed by the crate and not stored.
- `unit` is one of `m`, `rad`, `m/s`, `rad/s`, `N`, `N·m`, `kg`, `s`, `1` (no unit).
- Observations are listed as they are before normalisation, which belongs to the trainer (MP-06.1).
- Actions are in their unit, after scaling: the policy's bounded output from -1 to 1 maps linearly
  to `low` to `high` **(call)**. `description` must say what the number is relative to, for example
  an offset from the clip's angle or an angle from the rest pose.

**Rejected:** a size of 0 or different from the number of components; an empty description; a
duplicate term or component name; no observation or no action; `low ≥ high`; an unknown unit; a
layout version of 0.

**A change needs a new version.** Each task keeps its exported layouts in `layouts/` at the repo
root, `layouts/<name>.v<layout_version>.json`, all versions side by side **(call)**. The crate has
two functions:

- `check_exported(layout, folder)` fails when the file of this name and version is missing or
  differs in any key. Every layout has a test that calls it.
- `export(layout, folder)` writes the file, and refuses to overwrite one with other content.

So a changed layout fails the test, and the tool offers a new version as the only way to green.
Someone who edits an old file by hand can still get past it; the diff shows that, and it is left to
the reviews (engineering directive 4). `layouts/` is not protected: layouts belong to the phases
that own the tasks. P01 tests both functions with a layout in test code, exported to a temporary
folder, and ships no real layout.

### 6.4 Episode (`*.episode.msgpack`)

A stream of MessagePack values, each a map with named fields: one `header`, one `step` per physics
step, one `end`. Steps are appended while the episode runs.

| Record | Content |
|---|---|
| `header` | `format`, `version`; `body` and `scene`, whole; `clips[]` (`sha256` of each clip of the scene, in order); `controller` (text: what drove the motors, for example a policy file and its hash); `conditions?` (as in §6.7, for example the control delay); `physics` (§6.8); `commit`; `rewards[]` (names of the reward terms); `start[]` (state of every part before step 0) |
| `step` | `step`; `parts[]`; `targets[]`; `helper`; `contacts[]`; `rewards[]` |
| `end` | `steps` (how many), `reason`: `Finished`, `Fell`, `Stopped` |

- `parts[]`, in body order: `position`, `rotation`, `velocity`, `angular_velocity`, in the world, at
  the **end** of the step.
- `targets[]`, in the order of the axis list: `angle`, `velocity` (§5.3), as used **during** the
  step.
- `helper`: `force` and `torque` in the world, applied to the part with the role `Pelvis` during the
  step; zeros without a helper.

- `contacts[]`: `part`, `other` (`Ground` or `Part(index)`), `point`, `normal` (from `other` to
  `part`), `impulse` (N·s, along the normal, over the step). Only contacts with an impulse above 0;
  a contact between two parts appears once, with the lower index as `part`. Rapier merges contacts
  by default, and the impulses then sit in `solver_manifolds()`, not in `manifolds()`.
- `rewards[]`: one number per name of the header, as added to the return.
- Body and scene are in the header **as simulated**, after any randomisation (§6.9), so metrics use
  the masses that moved and the scene lists every shove. The seed is the scene's.
- So a recording can be replayed alone, also after the files have changed. Only the error against a
  clip needs one more file: the clip with the recorded hash. The caller computes the hashes.

`EpisodeWriter` takes any `std::io::Write`, `EpisodeReader` any `std::io::Read` and returns the
steps one by one. **Without loss** means: every float comes back with the same bits, NaN included.

**A file cut off** by a crash is still useful: the reader returns every whole step and then says
that the end is missing. It is never taken for a complete episode.

**Rejected:** a stream that does not start with a header; a header whose body or scene is invalid; a
clip hash that is not 64 lower-case hex digits, or not one per clip; an empty controller; a step
whose lists differ in length from the header; a part index that does not exist; step numbers that do
not count up from 0; an `end` with the wrong count; anything after `end`; an unknown key.

Episodes are not committed, except the example. They are not compressed **(call)**: a 30 s episode
has about 5 MB, and a reader that streams stays simple.

### 6.5 Strike reports (`*.strikes.json`)

| Key | Content |
|---|---|
| `episode` | the episode's file name |
| `detection` | `min_speed` (m/s), `min_gap` (steps), `window` (steps, ≥ 1) |
| `attempts?` | list of `part`, `first_step`, `last_step`: the punches that were started, given by the caller |
| `strikes[]` | `attempt?` (index), `part`, `step`, `velocity`, `relative_velocity`, `momentum_change`, `direction`, `helper_share` |

MP-07.2 finds strikes "as the P01 contract defines them", so this is the definition **(call)**:

- The **tip** is a part with the role `Striker`. Its **limb** is the chain of parts from the tip up
  to, but without, the part with the role `Chest` or `Pelvis`, whichever comes first. The
  **shoulder** is the anchor of the joint between the limb and that part.
- The **speed** is that of the tip relative to the pelvis: the length of the tip's velocity minus
  the pelvis's velocity, both of the parts' centres, in the world frame. So walking adds nothing.
- Only steps in which the limb **extends** count: `relative_velocity · direction > 0`. That leaves
  out the way back, which can be faster than the punch.
- **Without attempts**, a strike is an extending step whose speed is at least `min_speed` and the
  highest of all extending steps within `min_gap` steps on both sides. This is a search: a fast arm
  swing can be found too.
- **With attempts**, each has at most one strike: the extending step of highest speed from
  `first_step` to `last_step`, whatever its speed. An attempt without one stays without; it counts
  as a miss. R1 and R4 use attempts, because a spread over the successful punches only would look
  better than it is.
- The earliest step wins a tie. The first `window` steps of an episode do not count.
- `velocity` is the tip's in the world; `relative_velocity` the difference above.
- `momentum_change` is the limb's momentum (sum of mass times velocity) at `step` minus that at
  `step - window`, in kg·m/s. It is the momentum built up before the peak, not what a hit delivers;
  for a limb that starts at rest it follows the peak speed closely, which R1's reading has to
  consider.
- `direction` is the unit vector from the shoulder to the tip's centre at `step`, in the world.
- `helper_share` is the upward helper force in that step, at least 0, over the body's weight.
- The three detection values are recorded and have no default here. P07 and P08 choose them.

**Rejected:** a direction that is not of length 1; a negative helper share; strikes out of step
order or closer than `min_gap` for one part, or slower than `min_speed`, where there are no
attempts; with attempts, a strike without its index, outside its steps, on another part, or two for
one attempt; a strike that does not extend; a negative setting.

### 6.6 Scene (`*.scene.ron`)

| Key | Content |
|---|---|
| `name` | the scene's name |
| `body` | path of the body file, from the repo root, with `/` |
| `ground` | `Flat(friction)` or `Bumpy(friction, height, cell, size, seed)`: heights within ±`height` m on a square grid of `cell` m, `size` m wide, around the origin |
| `start` | `position` (x and z), `yaw` (about Y), `pose`: `Rest` or `Clip` |
| `clips?` | list of `file` (relative to `data/`), `start_step`, `from?` (s into the clip, 0 when left out) |
| `shoves?` | list of `part`, `start_step`, `steps`, `force` (N, world) |
| `helper?` | `hip_height`, `stiffness`, `damping`, `upright_stiffness`, `upright_damping`, `max_up_force`, `max_side_force`, `max_upright_torque` |
| `seed` | for everything random in the episode |
| `steps` | duration in physics steps |

- **The start (call).** With `Rest` the body stands in its rest pose; with `Clip` it has the pose
  and velocities of the first clip at `from`, which is also where that clip starts to play. The
  body, and with it the clip's path, is turned by `yaw` about the vertical axis and then moved
  sideways so that the pelvis starts above `position`. The clip keeps this placement for the whole
  episode. The clip's own heading is not removed. On bumpy ground the body starts higher by
  `height`, so it never starts inside the ground. How a clip's height follows the bumps later is
  P08's part.
- **The bumpy ground (call)** is computed by `ground::heights(&Ground)` in the crate, so simulation
  and viewer agree without sharing Rapier. Every grid point gets an independent height, evenly
  spread over ±`height`, from a small generator (SplitMix64) seeded with `seed` alone. The page
  gives the order of the grid points, and a test holds known values. P02 turns the grid into a
  collider.
- `clips` is a list because MP-08.5 starts a punch during a walk **(call)**: the first clip is the
  base and starts at step 0. How a later one is laid over it is P08's part.
- `helper` is not named in MP-01.6, but MP-08.2 makes its three limits settings of the scene
  **(call)**. Without the key there is no helper.
- The files a scene names are not opened by its validator: CI has no clips.
  `scene::check_with_body(&Scene, &Body)` checks the names of shoved parts; whoever loads both calls
  it, and so does the episode reader.

**Rejected:** a duration of 0; a shove or clip that starts at or after the end; a shove of 0 steps;
a first clip that does not start at step 0, or clips out of order; the pose `Clip` without a clip;
an absolute path, one with `..` or with `\`; negative friction, height, gain or limit; a cell size
or ground size that is not positive, or a ground size that is not a whole number of cells; a
negative `from`; with the body, a shove on a part it does not have.

### 6.7 Results (`docs/results/*.json`)

| Key | Content |
|---|---|
| `question?` | `R1` to `R4` |
| `command` | the command line as typed |
| `commit`, `dirty` | the full git commit, and whether tracked files had changes |
| `machine` | `os`, `arch`, `cpu`, `cores` |
| `physics` | `rapier` with the settings of §6.8 and the Rapier version, or `not_used` with a reason |
| `seeds[]` | the seeds used |
| `values[]` | `name`, `value` (f64), `unit` (free text), `conditions?` (map from name to text or number) |

- `conditions` tells the points of a sweep apart (`{"max_up_force": 300, "scene": "bumps-1"}`), so
  sweeps, benches and evaluations use one format. A pair of name and conditions occurs once.
- `not_used` is for numbers that no Rapier world took part in: MP-05.3 benches the bridge with a
  stand-in environment. The key itself is always required, and a file with a `question` needs
  `rapier` **(call)**.
- Python may write a results file too; the check `results` judges it like any other.
- A dirty commit is allowed and shown; whether such a file may be committed is for the review.

**Rejected:** a commit that is not 40 lower-case hex digits; an empty command, machine field, unit
or `values`; 0 cores; the same name and conditions twice; `not_used` without a reason or together
with a `question`.

### 6.8 Physics settings (part of episode and results)

`rapier_version`, `features[]` (Rapier's cargo features that are on, sorted), `steps_per_second`
(60, so `dt` = 1/60), `gravity` (vector), `joints` (`Impulse` or `Multibody`), `solver_iterations`,
`internal_pgs_iterations`, `stabilization_iterations`, `warmstart_joints`, `max_ccd_substeps`.

The simulation (P02) sets exactly these; every other setting of Rapier stays at the default of the
recorded version. A phase that wants to change another one adds it here first. The type compares
with `==`, and `differences(&self, other)` lists the keys that differ, for the message when a policy
or recording is loaded under other settings (engineering directive 6).

**For policies** the settings also have a JSON text of their own (`to_json`, `from_json`). The
bridge (P05) hands it to Python, the trainer (P06) stores it unchanged beside the checkpoint and the
ONNX file, and Rust compares it when it loads the policy. Python never interprets it **(call)**.

**Rejected:** 0 steps per second or 0 solver iterations; an empty Rapier version. The validator does
not require the values of G1: it describes what ran.

### 6.9 Randomisation

Formats hold concrete values only; no file has a range **(call)**.

- The ranges (P09: friction, mass, motor strength, delay, shoves) belong to the configuration of the
  task, and so does a list of bodies or scenes to choose from.
- At the start of an episode the task turns base body, base scene, ranges and seed into one concrete
  `Body` and one concrete `Scene`, with every shove of the episode in `shoves`, and validates both.
  Nothing is written to disk for that. The simulation sees only the result, and a recording holds
  it.
- What has no key of its own, such as the control delay, goes into the header's `conditions`.
- Changing the size of a body needs its clips retargeted again; `clip::check_with_body` refuses a
  clip that no longer fits. The umbrella plans no such change.

## 7. The gate

The build PR changes protected paths, as the umbrella says, so it waits for Jann. For P01 that
overrides "never change protected paths on this branch" in the skill, as it did for P00.

- **Check `results`** (`docs/gate.md` §1), a module in xtask that uses the crate. The subcommand is
  `cargo xtask results`, like every check, with the alias `results-check` of MP-01.7. In
  `docs/results/`, at any depth, every `*.json` must validate as a results file. Any other file is a
  finding, except `.gitkeep` and `answer.md`, which MP-11.2 generates. It looks at tracked files and
  at new files git does not ignore. A finding names the file and the path of the key and never
  repeats a value, because the CI runner reads commands from output.
- **When it runs:** always, for docs-only changes and gate documents too, because `docs/results/` is
  a non-code path. `docs/gate.md` §1 (its table "When a check is not needed"), `runs_for_docs` and
  `runs_for_gate_docs` change together; the tests that leave `results` out (`gate_doc.rs`,
  `workflows/ci.rs`) stop doing so.
- **Contracts are code:** `docs/contracts/**` goes into `always_code`, or a broken example, or a
  page that no longer fits its format, would be merged without a test run. `docs/gate.md` §1 says
  so.
- **The cached xtask:** its cache key names the sources of the binary, and with this phase those
  include `crates/motion-formats/**`. The key is written twice (`.github/actions/setup`,
  `.github/actions/xtask`); both change, and a workflow test compares the key with the local crates
  xtask depends on. Otherwise CI could judge results with an old validator.
- **The crate is protected (call):** `crates/motion-formats/**` joins `gate/protected-paths.toml`
  and `docs/gate.md` §5. `CLAUDE.md` already makes contract changes wait for Jann; since the code is
  the contract, this enforces it, and an implementation PR cannot loosen the validator behind
  `results`. The cost: a later fix in the crate is a PR of its own that waits.
- `.gitattributes` gets `*.msgpack -text`: git guesses text or binary from the content and could
  change bytes in an episode.

## 8. How each criterion is proven

| AC | Tests |
|---|---|
| MP-01.1, .2, .5, .6 | the example loads; one test per rejection of §6; save and load give the same value |
| MP-01.3 | the same; a changed term, size, unit or order fails `check_exported`; a new version passes; `export` refuses to overwrite |
| MP-01.4 | the same; a round trip compares bits, with NaN, infinities and -0.0; a cut file at every byte of a small episode never panics and never counts as complete |
| MP-01.7 | the same; the check against a temporary `docs/results/`: valid, broken, wrong type of file, `answer.md`, empty folder; and in the gate for a docs-only change |
| MP-01.8 | a test that goes through every format and loads its example; the rejection tests above |

A rejection test takes the example, changes one thing and checks the path in the error. The angles
of §5.3 have tests with known answers (one axis, two axes, a turned frame, `w < 0`, ±π) and a round
trip. One test compares `joint_angles`, its way back and the target velocity with Rapier itself:
`rapier3d` `=0.36.1` is a **dev-dependency** of the crate for that, never a dependency **(call)**.
The known answers alone come from the same formula as the code.

The example episode is a few steps long and built in code; a test compares the file with that value,
so it cannot get stale unnoticed. All examples are synthetic and say so where the format has text.

## 9. Interfaces for other phases

| Phase | Uses |
|---|---|
| P02 | `body`, `scene`, `physics`, `angles`; writes `bodies/human.body.ron` |
| P03 | `clip` (writes), `body` (reads), `angles` |
| P04 | `EpisodeWriter`, `EpisodeReader`; its recorder interface passes the `step` record |
| P05 | `layout`: exports the JSON, checks it against `layouts/`; passes on the JSON of `physics` |
| P06 | the layout JSON, read in Python, and the physics JSON, both kept beside checkpoint and ONNX file |
| P07 | `EpisodeReader`, `strike` and its definition, `results` |
| P08 to P12 | all of the above through those phases |

Each format has a page `docs/contracts/<format>.md`: its keys, units, rules and rejections, taken
from §5 and §6, with a link to the example. `docs/contracts/README.md` lists them, with the
conventions of §5.1 and §5.3 and how a contract is changed. The pages explain and the code decides;
a difference between them is a bug.

**A change to a contract** raises its `version`, changes page, code and example in one PR of its own
that waits for Jann, and is announced to the sessions that use it (`CLAUDE.md`, "Parallel
sessions").

**Contracts used:** none. **Contract changes needed:** none, this phase writes the first ones.

## 10. Risks

| Risk | Handling |
|---|---|
| A format misses something a later phase needs | The entries of P02 to P12 were read against §6. Knowingly left out: the target and due time of a strike (P12, optional, adds them as a version 2) and how a second clip is laid over the first (P08). The change process covers the rest |
| The angle measure is not what animators expect | It is documented as such; formats store rotations as quaternions, and angles only where motors use them |
| A ball joint turned far from its rest pose is driven to a wrong pose | A property of Rapier's motors (§5.3). P02 chooses the rest pose and limits for it |
| The page and the code of a format drift apart | A test compares the keys of the example with those the page names |
| A protected crate slows wave 1 down, for bugs in `angles.rs` and `ground.rs` too | Accepted: a silent change there would break sessions that build at the same time |
| xtask now depends on a crate of the workspace, so a broken crate stops the gate from building | It would fail `clippy` and `test` as well; CI still turns red |

## 11. Review Focus

The inputs most likely to break this phase:

- Version 2 with keys version 1 does not know; `format` missing, wrong, or not first; a text file
  with a BOM or CRLF; an empty file; text after the value.
- `NaN` and `inf` in RON; numbers that overflow `f32` into infinity, in JSON too; `3.1415927`
  (allowed) and the next larger `f32` (not); integers where floats are expected.
- An unknown key inside a shape or another enum variant; a duplicate key; a cycle in joints or
  skeleton; two trees.
- A cyclic clip whose closing rotation is `-q` instead of `q` (the same rotation); an attempt with
  no extending step, or one that reaches past the end of the episode.
- A quaternion of length 0; one with `w < 0`; three angles that cannot belong to one rotation.
- An episode cut off at any byte; two episodes in one file; a header alone; a huge length prefix in
  a damaged file (it must not allocate that much).
- `results` on a docs-only branch, with an empty or missing `docs/results/`, with a file git
  ignores, with upper-case `.JSON`; values in messages that contain workflow commands (`::error`).
- A pull request that changes only the crate: the jobs must not take the cached xtask of `main`.

## 12. Left to the plan

The order of tasks, the exact Rust names, the contents of the examples within §6, and how the tests
are split into files.
