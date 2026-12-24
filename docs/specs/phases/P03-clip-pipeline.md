# P03 · Clip pipeline — phase spec

Status: accepted when Jann merges this file · 24 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P03
Decision: `docs/decisions/0008-one-sampler-and-no-pose-past-the-end.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming, or a proposal shown there that Jann
accepted without a change. **(call)** is a choice of this spec that was not discussed; correct it in
the review.

## 1. Goal

A real walk and a real punch, turned into clips that fit our human body, and one sampler that says
at any time which pose the clip has and how fast every joint turns. P08 drives motors with it, P10
learns to follow it, P07 measures against it.

**Not in this phase:** motors, physics, a viewer, laying one clip over another, following bumps
(P08), glTF or FBX import, own recordings, editing clips beyond cutting and closing a loop.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-03 Clip pipeline**
- MP-03.1 A BVH file imports into a clip of the P01 format; a malformed file gives a typed error
  that names the line.
- MP-03.2 Retargeting maps a clip to a body file by a joint map, copies local rotations, and scales
  root motion by leg length.
- MP-03.3 The sampler gives target angles **and** target angular velocities for any time,
  interpolated, with looping for cyclic clips.
- MP-03.4 `motion fetch-clips` downloads or converts the clips named in a list into `data/` and adds
  their entries to `data/LICENSES.md`; it refuses a clip whose licence id is on the G8 list.
- MP-03.5 One walk clip and one punch clip from an allowed source play kinematically on the human
  body (positions only, no motors) and pass the clip validator.

## 3. State of the art

Checked on 24 Dec 2026. Probes ran on macOS (Apple silicon) with the pinned Rust 1.99.1.

| Part | Candidates | Finding | Choice |
|---|---|---|---|
| BVH parser | [`baozi-format-bvh`](https://github.com/Latias94/baozi) 0.2.2 (MIT/Apache, 10 Dec 2026) | Probed: reads all 149 ACCAD files. In strict mode it refused all eleven broken inputs tried, with the right line where it gives one; two errors had only a byte offset. The default mode accepts a short row silently. Three weeks old, no users to speak of | **Used, strict mode, pinned exactly** |
| | [`bvh_anim`](https://github.com/burtonageo/bvh_anim) 0.4.0 (MIT, 2019) | Probed: reads all 149, but counts lines from 0, gives no line for a short row, and accepts NaN, duplicate names and a frame time of 0 | Fallback |
| | [`bvh_anim_parser`](https://docs.rs/crate/bvh_anim_parser/1.0.1) 1.0.1, [`avatar-anim`](https://crates.io/crates/avatar-anim) 0.1.3 | The first depends on the `cargo` crate itself; the second is LGPL-2.1 | No |
| Retargeting | [GMR](https://arxiv.org/html/2510.02252v1) (MIT, Python), 2025 | The current open method for humanoids solves for positions (inverse kinematics). MP-03.2 asks for copied rotations, and G6 keeps Python to where a phase uses it | Own code, about one small module |
| Sampler | – | Not searched for further: it has to follow our clip format and our angle measure (P01), which no crate knows | Own code |
| Maths | [`glam`](https://github.com/bitshifter/glam-rs), already in the lock file through Rapier | Maintained | `glam`, a version already in `Cargo.lock` |
| Download, zip, hash | [`ureq`](https://github.com/algesten/ureq) 3.6.0, [`zip`](https://github.com/zip-rs/zip2) 9.10.1, `sha2` (in use) | Looked up, not probed | These |

**Are we rebuilding something that exists?** No parser, download or archive code is ours. **Is the
plan still the state of the art?** For retargeting, knowingly not: position solving is newer. Copying
rotations is what the AC asks for, and §3.2 shows what it costs here.

### 3.1 Clip sources

Licence statements read at the source on 24 Dec 2026.

| Source | Licence there | Finding |
|---|---|---|
| [ACCAD Open Motion Project](https://accad.osu.edu/research/motion-lab/mocap-system-and-data), "Male 2", 149 BVH files | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) | Walks and named punches by one actor, one zip of 7 MB. 13 files at 120 frames/s, 136 at 30 |
| [100STYLE](https://www.ianxmason.com/100style/) | CC BY 4.0 (author's page and [Zenodo](https://zenodo.org/records/8127870)) | Locomotion only. 1.5 GB zip; the single-file link answered "quota exceeded" |
| [Quaternius](https://quaternius.com/packs/universalanimationlibrary2.html) | CC0 | Animated by hand, needs a glTF importer; clip names not checked |

**(Jann)** Walk and punch both come from ACCAD "Male 2": `Male2_B3_Walk` and `Male2_E4_CrossRight`.
CC BY allows commercial use with credit and does not mention machine learning; we read that as
allowed under G8. This is a reading, not legal advice. G8 bans AMASS, which as far as we know also
holds ACCAD data; ours comes from Ohio State directly, under its own licence.

### 3.2 What the data showed

A throwaway prototype ran §5.2 on the real files with P02's draft joints and the actor's own limb
lengths.

- **The zero pose is no standing pose.** With all rotations 0 the spine is bent and both arms point
  the same way. Copying rotations without a correction gives a broken body.
- **What the hinge joints lose.** P02 plans an elbow that turns only about Y and a knee only about X.
  The clip also has forearm twist, so up to 51° of turn (jab, right elbow) is dropped.
- **What is left is good:**

| Clip | Fist, largest distance to the actor's | Peak fist speed, actor → ours |
|---|---|---|
| Cross right, right fist | 2.4 cm | 7.56 → 7.52 m/s |
| Cross right, left fist | 5.9 cm | 2.08 → 1.97 m/s |
| Walk, left / right | 5.1 / 5.3 cm | 3.53 → 3.47 / 3.97 → 3.99 m/s |

- **The walk nearly loops:** frames 46 to 169 (1.03 s) differ by at most 3.2° in a joint and 0.9 cm in
  hip height.
- **Interpolation matters for velocities.** The walk thinned from 120 to 30 frames/s, compared with
  the original (largest error of the angular velocity, rad/s):

| Joint | Straight (slerp) | Smooth (cubic) |
|---|---|---|
| Forearm | 1.80 | 0.22 |
| Upper arm | 1.54 | 0.21 |
| Shin | 2.10 | 0.26 |
| Foot | 4.04 | 0.53 |
| Thigh | 1.60 | 1.54 |

## 4. Architecture

**How the rest pose is corrected** (Jann chose on 24 Dec 2026)

| Option | Trade-off |
|---|---|
| **A. Written in the joint map (chosen)** | Each part names its source bone and how that bone's axes lie in our T-pose. Once per skeleton, readable, testable; careful work up front |
| B. Calculated from bone directions | Nothing to write, but a direction does not say how a bone is rolled, and a wrong roll silently loses part of the bend of a one-axis elbow |
| C. Taken from a standing frame | Less to write, but the slouch of that frame ends up in every clip |

**When it happens (call):** clips are prepared once, by `motion fetch-clips`, and stored as
retargeted clip files. The contract already asks for this: scenes take only retargeted clips. When
the body changes, the command runs again; `check_with_body` refuses the old files.

**Which code goes where**

| Where | Holds | Used by |
|---|---|---|
| `crates/motion-formats` **(Jann)** | forward kinematics and the reachable rotation of a joint (§5.4) | P02, P04, P07, P03 |
| `crates/motion-clips` **(call)** | the sampler, part velocities, the placing of a clip in a scene | P07, P08, P10 |
| `crates/motion-import` **(call)** | BVH import, joint map, retargeting, clip list, download, licence table | only the command |
| `crates/motion-cli` | `src/commands/fetch_clips.rs`: arguments and output | – |

The split into two crates keeps the network, the archive reader and the young BVH crate out of the
simulation and the trainer. All state is in files; the sampler is an immutable value, so many
environments can share one.

The `motion` command line is a joint proposal of P02, P03, P04 and P07: one thin crate
`crates/motion-cli`, binary `motion`, clap, one module `src/commands/<name>.rs` and one enum line per
command, the logic in each phase's library crate. The first build session to start, by default P02,
creates the skeleton in its own small PR after asking the others. P02 puts it to Jann; Jann's answer
there is binding here.

## 5. Design

### 5.1 BVH import (MP-03.1)

`motion_import::bvh::import(text, options) -> Result<Clip, ImportError>` gives a raw clip (no `body`).

- `baozi-format-bvh` in **strict** mode. Its Euler angles become quaternions in our code, in the
  channel order of the file, with `libm` (§5.6).
- `options` has the unit (metres per file unit; 0.01 for ACCAD) and the clip's name and source.
- The rate is 1 / frame time, rounded to the nearest whole number when within 0.1 % (0.0333333 → 30).
- End sites are not bones of the clip.
- Refused with a typed error: any parser error; a second root; a bone other than the root whose
  position channels move, because a clip cannot hold that; fewer than 2 frames.
- **Every error of a malformed file names the line.** Where the parser gives only a byte offset, the
  line is counted from it.

### 5.2 Retargeting (MP-03.2)

`motion_import::retarget::retarget(clip, map, body) -> Result<Retargeted, RetargetError>`.

**The joint map** is a RON file, one per source skeleton: `clips/accad-male2.map.ron`. It is no
contract, because only this crate reads it. Unknown keys are refused, and it has an integer
`version`.

| Key | Content |
|---|---|
| `ankle_height` | the height of the source's ankle above the ground when standing, m |
| `parts` | for every part of the body: `part`, `bone`, `x`, `y` |

`x` and `y` are the directions of the body's X and Y axes in the T-pose, written in the bone's own
axes. Together they are the fixed turn `C` of that part. The file is refused when they are not
perpendicular within 1°, when a part is missing or comes twice, or when a bone is not in the clip.

Per frame:

1. **Rotations.** A part's world rotation is its bone's world rotation times `C`. A joint's rotation
   is inverse(parent part) · child part. Bones without a part, such as the collarbones, are thereby
   folded into the next part. Where bones and parts match one to one and `C` is the same for both,
   this is a plain copy of the local rotation.
2. **Reachable (call).** The joint's rotation is replaced by the nearest one its axes allow, with the
   rule of the body contract. Otherwise the clip would hold poses that the body cannot take, and the
   position error of R3 (limit 5 cm) would start at up to 6 cm (§3.2) before anything is simulated.
   The command prints how many degrees each joint lost.
3. **Root.** The scale is the body's leg length over the source's: hip to knee plus knee to ankle,
   the mean of both legs. The middle between the hip joints follows the source's, times the scale;
   the pelvis centre follows from it. Then one constant height is added, so that a source ankle at
   `ankle_height` puts our ankle where the rest pose has it. The feet are not corrected further.

Limits are not applied: a pose beyond a joint limit is kept and reported.

**Values for ACCAD "Male 2"**, from the prototype. They come from bone directions, the axis the elbows
and knees really bend about in five clips, and `Male2_A1_Stand`. The build derives them again with a
test and may correct them. `ankle_height` is 0.073.

| Part | Bone | `x` | `y` |
|---|---|---|---|
| pelvis | Hips | 0.009, -0.024, -1.000 | 0.938, 0.346, 0.000 |
| chest | Spine1 | 0.011, -0.026, 1.000 | 0.967, 0.253, -0.004 |
| head | Head | 0.035, -0.986, 0.163 | 0.993, 0.052, 0.104 |
| left_upper_arm | LeftArm | 1.000, -0.002, -0.006 | 0.003, 0.985, 0.174 |
| left_forearm, left_hand | LeftForeArm, LeftHand | 1.000, 0.000, 0.012 | 0.007, 0.839, -0.544 |
| left_thigh | LeftUpLeg | 0.998, 0.057, 0.021 | -0.060, 0.981, 0.187 |
| left_shin | LeftLeg | 0.964, 0.095, -0.247 | -0.074, 0.993, 0.092 |
| left_foot | LeftFoot | 0.999, -0.034, -0.022 | 0.034, 0.999, 0.039 |
| right_upper_arm | RightArm | -0.999, 0.002, -0.042 | 0.005, 0.998, -0.066 |
| right_forearm, right_hand | RightForeArm, RightHand | -1.000, 0.000, 0.004 | 0.003, 0.731, 0.682 |
| right_thigh | RightUpLeg | 0.995, -0.043, -0.092 | 0.060, 0.981, 0.185 |
| right_shin | RightLeg | 0.996, -0.076, 0.042 | 0.072, 0.993, 0.094 |
| right_foot | RightFoot | 0.996, 0.061, -0.062 | -0.059, 0.998, 0.031 |

### 5.3 The sampler (MP-03.3)

In `motion-clips`. Names may change in the plan, behaviour may not.

```rust
impl ClipSampler {
    /// Runs `clip::check_with_body` first.
    pub fn new(clip: &Clip, body: &Body) -> Result<Self, ClipError>;
    /// `None` before 0 and past the end of a clip that is not cyclic.
    pub fn sample(&self, seconds: f64) -> Option<Pose>;
    /// The nearest end's pose, at rest, where `sample` gives `None`.
    pub fn sample_held(&self, seconds: f64) -> Pose;
}
```

- **A `Pose`** has the root's position, rotation, velocity and angular velocity in the world, and per
  joint, in `body.joints` order, the rotation and the angular velocity relative to the parent, in the
  joint frame on the parent's side. `Pose::targets(&body)` gives angle and angular velocity for every
  axis in the axis order of the contract, using `motion_formats::angles`.
- **The end of a clip (Jann).** Past the end of a clip that is not cyclic there is **no pose**.
  Holding the last pose is the separate call `sample_held`, which the caller has to choose. A metric
  then skips such a step instead of measuring against a frozen pose. The end itself has a pose, with
  1 µs of tolerance for rounding.
- **Cyclic clips wrap** and go on: each cycle adds the way and the turn between the first and the
  closing frame. The curve runs through the seam, so velocities do not jump there. Time is `f64`, so
  a long episode does not lose precision.
- **Between frames (Jann):** a cubic curve through the frames; for rotations in the rotation vector
  between two neighbours. A frame's velocity is the mean of the two intervals beside it, at the end
  of a clip that is not cyclic that of the one interval. The angular velocity is the exact derivative
  of the curve, so angle and velocity never disagree.

**Part states:** `part_states(&body, &pose)` gives position, rotation, velocity and angular velocity of
every part, for a start pose `Clip`.

**Placing a clip in a scene:** one function follows `docs/contracts/scene.md`, "The start": time
`from + (t - start_step·dt)`, turned by `yaw`, moved so that the pelvis starts above `position`. It
works for the first clip of a scene; how a later clip is laid over it, and the height on bumps, stay
with P08. **`from` at or past the end of a clip that is not cyclic is an error** when the scene is set
up **(Jann)**.

### 5.4 Shared code in `motion-formats`

A small PR of its own at the start of the build. The crate is a protected path, so it waits for Jann.
No format changes and no version rises.

- `part_poses(body, root_position, root_rotation, joint_rotations)`: position and rotation of every
  part in `parts` order. The joints may be listed in any order. A wrong number of rotations is an
  error; NaN goes through, so a failed simulation stays visible.
- `reachable_rotation(rotation, joint)`: the rule that `joint_angles` already applies inside, made
  public without going through angles and back.
- `docs/contracts/README.md` and `body.md` name both.

### 5.5 `motion fetch-clips` (MP-03.4)

`motion fetch-clips [--list clips/clips.ron] [--data data]`

**The clip list** `clips/clips.ron` is committed and holds no motion. It names the body file and, per
clip: `name`, `title`, `author`, `url`, `licence`, `sha256` of the download, `member` (the file inside
the zip, left out for a plain BVH), `unit`, `map`, `first` and `last` frame (counted from 0, both
included; the whole file when left out), and `play`:

- `Cycle`: the cut is closed to a loop and turned so that one cycle moves along +Z.
- `Once(heading: …)`: the direction in the file, in degrees about Y, that becomes +Z.

Either way the clip starts with the pelvis above the origin. The heading matters because a scene
keeps the clip's own.

The first two entries, both from
`https://accad.osu.edu/sites/accad.osu.edu/files/Male2_bvh.zip`, SHA-256
`f30dc56f8557d4b9f1bd6b8b0c4218c076471de0a9c1a20f3bc4a8b776cc14b1`:

| Name | Member | Frames | Play |
|---|---|---|---|
| `walk` | `Male2_B3_Walk.bvh` | 46 to 169 | `Cycle` |
| `cross_right` | `Male2_E4_CrossRight.bvh` | all 74 | `Once`; the heading is the level direction in which the right fist moves at its peak speed, measured in the build |

**Closing a loop (call).** The gap between first and last frame is spread evenly over the cycle for
every joint and for the root's height and rotation, so the closing frame meets the contract and the
walk goes straight. A gap above 6° in a joint or 3 cm in height is refused: then the cut is wrong.

**One run,** clip by clip:

1. The licence is checked before anything is downloaded.
2. A BVH that is there with the hash of its table row is not downloaded again. Otherwise the file is
   fetched over HTTPS, at most 100 MB, and its SHA-256 compared with the list. Plain HTTP is
   refused, after a redirect too; only the tests may allow it, for a server on the same machine.
3. Only the named member is read from the zip, and written under a name we choose, so a path inside
   the archive cannot leave `data/`.
4. Import, cut, retarget, close, validate, `check_with_body`, and the kinematic check of §5.7.
5. Files are written to a temporary name and renamed: `data/<source>/<member>` for the BVH and
   `data/clips/<name>.clip.json`. Then their rows in `data/LICENSES.md` are added or replaced; other
   rows stay as they are, and an unchanged file keeps its date.

A failed clip changes neither its files nor its rows; the others go on, and the command ends with an
error.

**Licences.** Allowed ids: `CC0-1.0`, `CC-BY-3.0`, `CC-BY-4.0` and `LicenseRef-Own` for own
recordings. Everything else is refused, an unknown id too. The G8 names (AMASS, LAFAN1, Bandai Namco,
Mixamo, ActorCore, HiPHI, CMU until Jann confirms it) and every id with `NC` or `ND` get a message
that says why. A G8 name in the title or address is refused as well, whatever id is given. The row's
source column holds author and title, and for our clip files the word "retargeted", because CC BY asks
for credit and for a note on changes.

### 5.6 The same file on every machine

`data/LICENSES.md` is committed with a hash of every clip file, and `data-licences` compares them. If
Windows and macOS computed a clip differently in the last digit, the gate would fail on one of them.
So everything in `motion-import` that leads to a clip uses `libm` for sine, cosine and the like
instead of the system's version (`glam` has a feature for it), and `reachable_rotation` needs only a
square root. A test compares the hash of a synthetic clip, on all three systems of CI.

### 5.7 Playing kinematically (MP-03.5)

`play(clip, body)` steps through a clip at 1/60 s, a cyclic one for three cycles, and calculates every
part with `part_poses`: positions only, no Rapier. It **fails** on a value that is not finite or a
clip that does not fit the body. It **reports**, and `fetch-clips` prints: degrees dropped per joint,
degrees beyond joint limits, the lowest and highest point of the lower foot, and each striker's peak
speed. The report has no pass mark, because no source gives one.

## 6. How each criterion is proven

All fixtures are synthetic and say so. **CI never sees the real clips:** G8 keeps them out of git, and
a gate that downloads would fail with the network (`CONTRIBUTING.md` §4).

| AC | Tests |
|---|---|
| MP-03.1 | a small BVH with known angles, in two channel orders, gives known rotations; CRLF; one test per malformed input of §9 checks the type and the **line** |
| MP-03.2 | a BVH in our own T-pose is copied unchanged; one with a bent zero pose and its map gives the same clip; a known elbow bend plus twist keeps the bend; twice the leg length gives half the root motion |
| MP-03.3 | known angles and velocities at, between and beyond frames; velocity against the numeric derivative; the seam of a cycle; 1,000 cycles; the end, past the end, `sample_held`, `from` past the end |
| MP-03.4 | against a local HTTP server: download, second run without a download, wrong hash, missing member, too large, each refused licence before any request; the table afterwards passes `data_licences::run` |
| MP-03.5 | a synthetic walk and punch go through the whole path on `bodies/human.body.ron` |

The tagged test of MP-03.5 cannot prove the words "from an allowed source". That part is shown by a
real run of `motion fetch-clips`, on macOS in the build session and on Windows; its output goes into
the PR.

**Before P02's body exists (Jann):** tests use a stand-in, `tests/fixtures/standin.body.ron`, with the
15 part names, joints and axes of P02's draft (pelvis, chest, head, and left and right upper_arm,
forearm, hand, thigh, shin, foot; elbow only Y, knee only X, wrist Y and Z, the others all three). The
last task, MP-03.5 and the real clips, needs `bodies/human.body.ron` on `main`, so **the build PR
cannot be finished before P02's is merged.** Everything else can.

## 7. Interfaces for other phases

| Phase | Uses |
|---|---|
| P02 | `part_poses`; takes a start pose `Clip` as part states from outside. Must tell P03 when a part, joint or axis changes |
| P04 | `part_poses` for the ghost pose |
| P07 | sampler, `part_poses`, placing; skips steps without a pose |
| P08, P10 | all of `motion-clips`; `data/clips/walk.clip.json` and `data/clips/cross_right.clip.json` |
| P12 | the punch clip |

**Contracts used:** `clip` (writes), `body` and `scene` (read), `angles`. **Contract changes needed:**
none to a format; the two functions of §5.4.

**Agreements with other sessions,** for the ledger: the command line (P02, P04, P07); forward
kinematics written once, by P03 (P04, P07); one sampler and one placing function, by P03 (P07); no
pose past the end (P07); decision number 0008 (P07).

## 8. Risks

| Risk | Handling |
|---|---|
| The BVH crate is three weeks old | Pinned exactly, used in one module behind our own error type; `bvh_anim` is the fallback. Files are few and pinned by hash |
| P02's body changes after the map is written | The map names parts and axes only, not sizes; the run is repeated. A new axis or name is announced by P02 |
| The punch was recorded at 30 frames/s, so its true peak may lie between two frames | Our clip is what R1 compares with, so the comparison is fair; the actor's real peak stays unknown |
| Feet slide or dip into the ground a little, since only rotations are copied | Reported by §5.7. Correcting feet is outside MP-03.2 |
| ACCAD's address disappears | The hash pins the content; the clips are on Jann's machine after the first run. The list can name another address |
| Clips of one actor only | Enough for R1 and R3; the list and maps take more |

## 9. Review Focus

The inputs most likely to break this phase:

- BVH: a short row, a missing or an extra frame, NaN, a bad number, an unknown channel, a missing
  brace, a duplicate name, frame time 0, an empty file, CRLF, text that is not UTF-8, a second root, a
  non-root bone with position channels.
- Rotations near 180° and quaternions that flip sign between frames; the ACCAD bones have local turns
  up to 180°.
- Time exactly at the end, one rounding error past it, negative, after hours of cycles; a clip of 2
  frames; a cycle that also turns.
- Joints listed in an order where a child comes before its parent; a joint with a `frame`.
- A table row that was edited by hand, contains `|`, or ends without a newline; a run that is killed
  half way; `data` as a link to a folder.
- A redirect from HTTPS to HTTP; a zip whose member is larger than it claims.
- Windows: paths with `\` must be written with `/` in the table and in clip files.
