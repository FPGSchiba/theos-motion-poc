# P04 · Recorder and viewer — phase spec

Status: accepted when Jann merges this file · 24 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P04
Decision: `docs/decisions/0009-recorder-interface-and-rerun.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming. **(shown)** is a proposal he was shown
there and did not object to. **(call)** is a choice of this spec that he has not discussed; correct
it in the review.

## 1. Goal

Whatever steps a world can hand every step to a recorder without knowing what it does with it. One
recorder writes the episode file of P01, another shows the episode in rerun. `motion replay` opens
one recorded episode, or two next to each other, so that Jann can look at what a body did and compare
P08 with P10.

**Not in this phase:** the loop that steps the world and fills the records (P02 and the phases that
run episodes), metrics (P07), the choice of which training episodes are recorded (P05, P09), the
report of P11, meshes and skins, playing a clip that is no episode.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-04 Recorder and viewer**
- MP-04.1 A recorder interface takes episode steps; the simulation and the trainer depend only on
  the interface, never on a viewer.
- MP-04.2 A file recorder writes the episode record of P01; a rerun recorder shows bodies, contacts,
  helper force as an arrow and motor targets as a ghost pose.
- MP-04.3 `motion replay <episode>` opens a recorded episode in rerun.
- MP-04.4 Two episodes can be shown side by side, for the comparisons of P11.

## 3. State of the art

Checked on 24 Dec 2026. Probes ran on macOS (Apple silicon, 10 cores) with Rust 1.99.1.

| Part | Candidates | Finding | Choice |
|---|---|---|---|
| Viewer | [rerun](https://github.com/rerun-io/rerun) 0.47.0 (MIT/Apache-2.0, 16 Dec 2026) | Probed, §3.1. Several releases a month | rerun, fixed by MP-04.2 |
| | [Viser](https://arxiv.org/html/2507.22885v1) and [mjlab's viewers](https://mujocolab.github.io/mjlab/main/source/viewers.html) | Looked up. Python; mjlab's are tied to MuJoCo. Both of mjlab's viewers draw a transparent ghost at the target pose, the same idea as ours | Not used |
| Episode file | `EpisodeWriter` of `motion-formats` | Exists (P01) | Used as it is |
| Recorder interface | – | A trait of two methods over our own record; no crate can know it | Own code |
| Ghost pose | `part_poses`, the shared forward kinematics P03 writes in `motion-formats` | §8 | Used as it is |
| Starting the viewer | `rerun` on the `PATH`; [`uvx`](https://docs.astral.sh/uv/) with the package `rerun-sdk`; the viewer built into our binary | `uvx --from rerun-sdk==0.47.0 rerun` probed: works, 47 s for the first start (207 MB), then at once. Building the viewer in was not tried: it would add the whole user interface to our build | `uvx` |

### 3.1 What the rerun probe showed

- Two synthetic episodes of 1,800 steps with the example doll, ghost, contacts, helper arrow and
  bumpy ground were logged and written in 0.7 s (debug build); the `.rrd` has 2.8 MB. `rerun rrd
  verify` accepts it, and a headless viewer showed all of it, side by side on one timeline.
- The Rust SDK can set the layout of the views (`Blueprint`), but has **no function for the camera**.
  A view whose origin moves with the pelvis is not enough to follow the body: rerun's own camera
  stays on the middle of the whole scene. *Corrected in the build:* a camera row
  (`EyeControls3D`) that we add to the layout ourselves, relative to that origin, does it (§6.5).
- With the whole ground in the scene, rerun's default camera shows the doll far too small. With only
  the ground near the path it fills the view.
- **rerun writes files on a thread of its own and does not return its errors.** On a full disk every
  `log` call succeeded and only `flush_blocking` failed ("File-writer thread shut down prematurely").
- `--screenshot-to` takes its picture before all data has loaded. A headless viewer that is asked for
  a screenshot some seconds later shows everything.
- Cost: about 390 crates; 57 s for a cold debug build and 153 s for a release build of the SDK.
- `cargo deny` refuses it: [`paste`](https://github.com/dtolnay/paste) (RUSTSEC-2024-0436) and, through
  Arrow, [`chrono`](https://github.com/chronotope/chrono/issues/1768) (RUSTSEC-2026-0543) are
  reported as unmaintained, with no safe upgrade. `re_sdk` alone has both too. Licences, bans and
  sources pass.

**Are we rebuilding something that exists?** No: the viewer, the file format and the kinematics exist;
ours is the mapping of our record to rerun. **Is the plan still the state of the art?** Yes: replay
with a transparent ghost is what current motion-tracking tools do.

## 4. Architecture

### 4.1 How steps reach a recorder

| Option | Trade-off |
|---|---|
| **A. A direct call through a trait (chosen, Jann)** | Errors come back at once and in order, no threads. A slow disk slows the loop; P01 measured 3 ms of writing for an episode of 30 s |
| B. A channel to a writer thread | The loop never waits; errors arrive late, and every recorded environment needs a queue |

The interface and the file recorder are in a new crate `motion-record`, the rerun recorder in a new
crate `motion-viewer` **(Jann)**. In `motion-formats`, a protected path, every change to the interface
would wait for Jann.

```text
motion-formats  <-  motion-record  <-  motion-viewer (rerun)  <-  motion-cli: `motion replay`
                         ^
                         whoever runs episodes (evaluation, training)
```

`motion-sim` (P02) does not need `motion-record` at all: the caller owns the loop, the world fills one
`episode::Step` and the caller hands it on. **Nothing but `motion-cli` and later comparison tools may
depend on `motion-viewer`.**

### 4.2 rerun and the `deny` check

| Option | Trade-off |
|---|---|
| **A. Two exceptions in `deny.toml`, each with its reason (chosen, Jann)** | Both are "unmaintained", not a vulnerability. They hold for the whole workspace. A PR of its own that waits for Jann |
| B. The viewer in Python | `deny` does not see it; a second episode reader, ground and kinematics in Python, against decision 0006 |

### 4.3 Opening the viewer

| Option | Trade-off |
|---|---|
| **A. `uvx`, pinned to the SDK's version (chosen, Jann)** | `uv` is a tool of the gate already, and the versions always match; a large first download |
| B. A `rerun` installed by hand | No `uv` needed; the versions drift apart |

## 5. `crates/motion-record`

Depends on `motion-formats` and `thiserror` only.

```rust
/// Takes the steps of one episode.
pub trait Recorder: Send {
    /// Takes the next step.
    fn step(&mut self, step: &Step) -> Result<(), RecordError>;
    /// Ends the episode.
    fn finish(self: Box<Self>, reason: EndReason) -> Result<(), RecordError>;
}
```

- **One recorder is one episode.** Each recorder has its own constructor, which takes the `Header`;
  so it exists only once the world is built and its start state is known. No recorder is
  `Option::None`: training without recording builds no `Step` and pays nothing.
- `Send` and not `Sync`: an environment may move between threads but is stepped by one at a time.
  No recorder uses anything thread-local (agreed with P05).
- **When something fails (Jann):** after the first error of `step` the recorder is dead, a refused
  step included, and every later call returns `RecordError::Dead`. It never retries and never panics.
  What an error means is the caller's decision: **an evaluation or a measurement stops with the
  error; training drops the recorder, logs one warning and goes on.**
- **Dropped without `finish`:** the file holds the steps so far and no end record, which the reader
  reports as `Incomplete`. It never looks like a whole episode.
- **End reasons (agreed with P05):** time limit = `Finished`, a fall = `Fell`, a manual reset =
  `Stopped`.

`RecordError` (`thiserror`):

| Variant | When |
|---|---|
| `File { path, source: FormatError }` | the file cannot be created, written or finished, or a header or step breaks a rule of the format |
| `Viewer(Box<dyn Error + Send + Sync>)` | a recorder outside this crate failed; its own error is inside |
| `Dead` | an earlier call failed |

**`FileRecorder::create(path, &header)`** creates missing folders and writes through `EpisodeWriter`
over a `BufWriter<File>`. It refuses a path that exists (`create_new`), so no recording is lost
without anyone noticing; a caller that repeats a run chooses a new folder **(call)**. When creating
fails because the header is invalid, no file is left behind.

**`Tee::new(Vec<Box<dyn Recorder>>)`** feeds several recorders, for example a file and a viewer. `step`
goes to all of them, then the first error is returned and the `Tee` is dead. `finish` finishes all of
them, also after one fails, and returns the first error: a viewer that fails at the end does not cost
the file its end record. A dead `Tee` finishes nothing.

## 6. `crates/motion-viewer`

Depends on `motion-formats`, `motion-record`, `thiserror`, `tracing` and `rerun`, pinned in the
workspace with `version = "=0.47.0", default-features = false, features = ["sdk"]`.

### 6.1 Two layers

1. `picture`: pure functions from `Header` and `Step` to a plain value of what is to be seen (poses of
   body and ghost, arrows, points, the ground tiles to add). It has the maths, no rerun, and is
   tested with numbers.
2. `rerun_recorder`: writes a picture to a `RecordingStream`. It only translates.

`RerunRecorder::new(stream, side, &header)` implements `Recorder`; `Side` is `A` or `B` and gives the
entity root `/a` or `/b`. Replaying a file and recording a running episode use the same code. As rerun
hides its errors (§3.1), a failed viewer or `.rrd` is noticed only in `finish`, which calls
`flush_with_timeout` with 10 s and turns a failure into `RecordError::Viewer`.

### 6.2 What is shown

Everything is in world coordinates, right-handed with Y up.

| What | Entity below the root | How |
|---|---|---|
| Body | `body/<part>` | its shape, solid blue, logged when the part appears; a transform per step |
| Ghost | `ghost/<part>` | the same shapes in transparent orange, laid over the body **(shown)** |
| Helper force | `helper` | a red arrow, 1 m for the weight of the body, drawn 0.4 m beside the pelvis, since from its centre it is hidden inside the chest |
| Contacts | `contacts` | a green point and an arrow along the normal of impulse/dt, to the same scale |
| Ground | `ground/<tile>` | a grey mesh, §6.4 |
| Helper share | `plots/helper_share` | upward helper force over body weight, as a plot below the views |

- The weight is the sum of the masses times the length of `physics.gravity`; without gravity 1 m
  stands for 1,000 N **(call)**. A step without helper force or contacts clears the arrows.
- *Corrected in the build:* shapes are not static data. rerun's `Clear` does not hide a static shape;
  it only removes the transform, and the shape jumps to the origin.
- A rerun capsule runs along +Z from its first end; ours is centred and lies along `axis`. The shape
  gets a rotation and an offset once, below the part's transform.
- **Timelines:** `time` is `(n+1)·dt` for step `n`, from `steps_per_second`; `step` is `n`, the number
  that strike reports and problems use. `start` is at time 0 and step -1, without ghost and arrows.
  `time` is the one shown at first, as far as rerun lets us choose.
- **A failed simulation stays visible:** a part whose pose is not finite is cleared from that step on
  until it is finite again, and a text log entry names the part and the step once. The same holds
  for the ghost, arrows and the plot. Nothing not finite reaches rerun.
- `finish` writes the reason and the number of steps to the text log.

### 6.3 The ghost

The ghost is `part_poses` with the rotations `rotation_from_angles` gives for the step's targets, from
the **recorded** position and rotation of the pelvis at the end of the step: that is the pose the
targets should reach at that time, and an episode holds no target for the pelvis. So the ghost shows
the error of the joints and not a drift from the path **(shown)**.

### 6.4 The ground

- Heights come from `motion_formats::ground::heights`; a flat ground is a grid of 1 m cells at 0.
- **Only the ground near the path is shown (shown):** the ground is cut into square tiles, the fewest
  whole cells that make at least 2 m. When the pelvis comes within 2 m of a tile, the tile is added
  once, as static data. So a running episode works like a replay, without knowing the path ahead.
- Each cell with the corners `p00`, `p10` (one further in z), `p01` (one further in x) and `p11` is
  cut into `(p00, p10, p01)` and `(p10, p11, p01)`, as Rapier's height field does by default (parry
  0.31.1, `triangles_at`). A test compares the two through Rapier as a dev-dependency.
- Normals come from the neighbouring heights of the whole ground, so tiles show no seams.

### 6.5 The views and two episodes

One 3D view per episode, next to each other, and the plot below. `/a/follow` and `/b/follow` move with
the pelvis in x and z only, and are the origins of the views. With a camera that stands still relative
to that origin (§3.1), each view follows its own body and does not shake with its height. The layout
is sent as the active one: a running viewer would otherwise keep the layout of an earlier replay, and
with it hide a second episode.

With two episodes, both are in one recording and one timeline and start at time 0. Different
`steps_per_second` are fine, as `time` is in seconds. When one ends earlier, its last pose stays. The
views are named `A: <file name>` and `B: <file name>`.

## 7. `motion replay`

`motion replay <episode> [<second>] [--save <file.rrd>]`, as the module `commands/replay.rs` of
`crates/motion-cli`.

1. Each episode is read with `EpisodeReader` through a `BufReader` and fed to a `RerunRecorder`.
2. An `Incomplete` episode is shown as far as it goes, with a warning that names the number of steps.
   Any other error stops the command before a viewer opens, and names the file.
3. With `--save` the `.rrd` is written there and no viewer opens. P11 needs these files **(call)**.
4. Without it, the `.rrd` goes to a temporary folder and
   `uvx --from rerun-sdk==0.47.0 rerun <file>` opens it. The command waits until the viewer is closed
   and then removes the folder. The version is one constant, and a test compares it with
   `Cargo.lock`.
5. Without `uvx` the error says that `uv` is needed and that `--save` works without it. A viewer that
   ends with an error makes the command fail.

rerun is a normal dependency of `motion-cli`, no cargo feature **(call)**: the gate checks default
features only, so an optional viewer would go unchecked, and the cost is one build per cache.

## 8. Agreements with other sessions

| With | What |
|---|---|
| P02, P03, P07 | One crate `crates/motion-cli` (binary `motion`), one module and one enum line per command. The first build session to start creates it in a small PR, by default P02, after messaging the others (decision 0007, in P02's spec PR). P04 owns `commands/replay.rs` |
| P02 | The caller owns the loop: `step(&controls, &mut episode::Step)`, handed on by reference. `motion-sim` does not depend on `motion-record`. Contact points are recorded at the part's pose at the end of the step |
| P03 | `part_poses(body, root_position, root_rotation, joint_rotations)` in `motion-formats`: position and rotation of every part in `parts` order; NaN passes through. A PR of its own at the start of P03's build (P03 spec §5.4) |
| P05 | `Send`, not `Sync`; the meaning of a dropped recorder and of the end reasons (§5). Who asks for a recording, and named reward terms, are P05's and P09's |
| P07 | Metrics work on a whole episode in memory; a caller can collect it through the trait |

**Order for the build:** the exceptions in `deny.toml` must be merged before `rerun` is added; the
ghost needs P03's `part_poses`, and `replay` needs the skeleton of `motion-cli`. `motion-record` and
the rest of `motion-viewer` need neither. If one of the two is late, the build session asks the owner,
and does not write a second version.

**Contracts used:** `episode`, `body`, `scene` (ground), physics settings. **Contract changes
needed:** none.

## 9. How each criterion is proven

| AC | Test |
|---|---|
| MP-04.1 | A test loop drives a `Box<dyn Recorder>` stand-in. A test reads `cargo metadata`: no path leads from `motion-record` to `rerun`, and of the workspace only `motion-cli` depends on `motion-viewer` |
| MP-04.2 | File: a recorded episode reads back equal, bit for bit, NaN included. rerun: tests with known numbers on the `picture` layer (a target of 0 gives the rest pose, targets equal to the pose give a ghost on the body, arrow lengths, tiles), and a recording in memory that holds the entities of §6.2 |
| MP-04.3 | `motion replay` on the example episode with `--save` gives an `.rrd` that decodes and holds the entities; the command line for the viewer is tested without starting it |
| MP-04.4 | The same with two episodes of different length: both roots, and two 3D views in the blueprint |

CI does not open a viewer: tests need no network (`CONTRIBUTING.md` §4), and `uvx` downloads it. The
build session therefore opens one and two episodes in a headless viewer, takes the screenshot some
seconds later (§3.1), looks at it and attaches it to its report. It also runs `motion replay` once
with a window. On Windows Jann does that, with the command under "Needs Jann".

## 10. Risks

| Risk | Handling |
|---|---|
| rerun changes its API often | Pinned exactly; only `rerun_recorder` and the blueprint know it. No update without a reason |
| An exception in `deny.toml` hides a later, real problem | Each names one advisory; a new one for the same crate has a new number and fails |
| CI becomes slower | About 270 s of CPU time once, then cached. If the 15 minutes of `docs/gate.md` are in danger, it goes to "Needs Jann" |
| Windows starts and stops `uvx` differently | The path is passed as an argument, never through a shell; checked on Windows before the phase is done |
| The rerun viewer sends anonymous usage data | Its default; `rerun analytics disable` turns it off per user. The README of `motion-viewer` says so |

## 11. Review Focus

The inputs most likely to break this phase:

- A disk that is full in the middle of a step, in `finish`, and only in the last flush; a folder that
  cannot be written; a path that exists.
- `finish` after a failed `step`; `step` after a refused step; a `Tee` whose second recorder fails, in
  `step` and in `finish`; an empty `Tee`.
- An episode with 0 steps; one cut off inside the header and after some steps; one with another
  version.
- NaN in the pelvis (then follow, ghost and tiles have no place), in one part, in the targets, in the
  helper force; values near the largest `f32`.
- A pelvis that is not `parts[0]`; part names with `/`, spaces or umlauts in an entity path; two names
  that become the same path.
- A body that leaves the ground's edge; a cell larger than 2 m; a ground of 4096 cells with small
  cells; a path that crosses a tile again (the tile is added once).
- Capsules along each of the three axes; a joint with a `frame`; targets of joints that are not listed
  from the root outwards.
- Two episodes with the same file name, different bodies, different `steps_per_second`; the same file
  twice; file names with spaces on Windows.

## 12. Left to the plan

The order of tasks, exact Rust names below those given here, colours and line widths within §6.2, and
how the tests are split into files.
