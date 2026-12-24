# P02 · Doll and world — phase spec

Status: accepted when Jann merges this file · 24 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P02
Decision: `docs/decisions/0007-world-steps-and-motion-command.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming. **(shown)** is a proposal he was shown
there and did not object to. **(call)** is a choice of this spec that he has not seen; correct it in
the review.

## 1. Goal

A body file becomes a doll in a Rapier world that steps at 1/60 s, gives the same episode every
time, and hands out each step in the form of the episode contract. With it come the real human body,
`bodies/human.body.ron`, and `motion bench`. P08, P09 and P10 build on it.

**Not in this phase:** following a clip, the helper, shoves by schedule (P08), rewards, termination
and randomisation (P09), recording and viewing (P04), Python (P05).

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-02 Doll and world**
- MP-02.1 A body file builds a doll in a Rapier world: one rigid body and collider per part, one
  joint per joint entry, motors with the file's gains and torque limits.
- MP-02.2 `bodies/human.body.ron` describes a human of about 70 kg with 15 parts, and passes the
  body file validator.
- MP-02.3 The world steps at 1/60 s with the settings of G1; flat ground and a bumpy ground of ±5 cm
  are available by scene.
- MP-02.4 Determinism: two runs of the same scene give identical states at every step (G3).
- MP-02.5 Falling on bumps for 10 s gives no non-finite value, and the 99th-percentile joint gap is
  below 10 mm.
- MP-02.6 `motion bench` measures step time for 1, 9 and 30 dolls and writes a results file.

## 3. State of the art

Checked on 24 Dec 2026. The probes of this spec ran outside the repository on an Apple M1 Pro with
Rust 1.99.1 and `rapier3d` 0.36.1, using the types of `motion-formats`. Other builds loaded the
machine meanwhile, so the times below are rough.

| Part | What exists | Finding | Choice |
|---|---|---|---|
| World | `PhysicsWorld` in [`rapier3d`](https://crates.io/crates/rapier3d) 0.36.1 (Apache-2.0, 10 Oct 2026, the newest release) | Bundles the body, collider and joint sets and the pipeline, with `step()`. Used in the probes; it is `Send` | Used as it is |
| Body file to doll | [`rapier3d-mjcf`](https://crates.io/crates/rapier3d-mjcf) 0.36.1 (Apache-2.0) | Reads MuJoCo files. MP-01.1 fixes our own format | Own builder on `GenericJointBuilder`, about a page of code |
| Human body | [MimicKit](https://github.com/xbpeng/MimicKit) `humanoid.xml` (Apache-2.0), [DeepMimic](https://github.com/xbpeng/DeepMimic) `humanoid3d.txt` (MIT), [ProtoMotions](https://github.com/NVlabs/ProtoMotions) `smpl_humanoid.xml` (Apache-2.0) | The first two have our 15 parts, but are far lighter than 70 kg and have fixed wrists, which our format cannot express. All three rest with the arms to the sides or hanging. MimicKit has motors with damping = stiffness / 10 | Own numbers; the motor gains and torque limits start from MimicKit |
| Bumpy ground | Rapier's heightfield collider; `motion_formats::ground` | A ray cast down on the grid of `ground::heights` hits within 0.3 mm when rows are z and columns x | Both |
| Step timing | [`criterion`](https://crates.io/crates/criterion) 0.8.2, [`divan`](https://crates.io/crates/divan) 0.1.21 | Made to compare code versions; neither writes our results format, and a falling doll does different work in each step | `std::time::Instant` around the step |
| Machine | [`sysinfo`](https://crates.io/crates/sysinfo) 0.40.5 (MIT, 30 Nov 2026) | Gives the processor's name on all three systems (looked up, not probed) | `sysinfo` for the name, `std` for the rest |

Open Rapier issues that shape the design:
[#1053](https://github.com/dimforge/rapier/issues/1053) (sets restored from an older clone are solved
wrongly with a used pipeline), and [#1054](https://github.com/dimforge/rapier/issues/1054) and
[#1112](https://github.com/dimforge/rapier/issues/1112) (the feature `enhanced-determinism` does not
yet give the same result on every platform).

**Are we rebuilding something that exists?** No: Rapier does the physics, and what we write is the
way from our formats into it and back. **Is the plan still the state of the art?** Yes for a CPU
simulation in Rapier, which G1 and G2 fix.

## 4. Architecture

Jann chose on 24 Dec 2026.

### 4.1 How the steps are handed out

| Option | Trade-off |
|---|---|
| **A. The caller owns the loop: `world.step(&controls, &mut step)` (chosen, Jann)** | The simulation knows neither recorder nor Python, and Python can decide when to step. Every caller writes a short loop |
| B. The world owns the loop and calls observers | Less code per caller, but it does not fit Python stepping the world |
| C. A channel to another thread | A slow viewer cannot hold up the physics, but every step is copied. P04 can still do this behind its recorder |

```text
Body ─┐                    Controls (targets, helper, pushes)   <- P08, P09
Scene ┼─> World::new ─> World ──step──> episode::Step ─┬─> rewards added by the caller (P09)
start ┘   (settings)                                   ├─> recorder (P04)
                                                       └─> observation (P05, P09)
```

### 4.2 The rest pose

Each of 11 arm poses was held with the shoulder's motors while the hand got 60 pushes of 8 N·s in
random directions. The table counts how often the arm came back to its pose.

| Rest pose | Walk, guard, punch | Arm swung back 45° | Overhead, raised sideways / to the front |
|---|---|---|---|
| **Arms out to the sides, T-pose (chosen, Jann)** | 60 of 60 | 60 | 60 / 2 |
| Arms hanging | 60 | 60 | 0 / 9 |
| Arms forward | 60 | 38 | 60 / 60 |

- The arm raised to the front until it points up is 173° from the T-pose, so it does not hold. The
  same direction reached sideways is 80° away and does. The poses differ in the arm's twist. A clip
  that needs the first one has to be found out by P03 or P08; walk and punch do not.
- **Damping matters.** With 30 % of the damping, a straight punch with the thumb up (120° from
  rest) came back only 47 times. So the shoulder keeps damping = stiffness / 10.
- A pose with the arms halfway down is not possible: a shape can only lie along a world axis.

### 4.3 The `motion` command line

A joint proposal of P02, P03, P04 and P07 **(Jann)**, over one program per phase, which would not
give the `motion` command that the ACs name.

- `crates/motion-cli` builds the binary `motion` with `clap`. Each command is one module
  `src/commands/<name>.rs` with its arguments and its `run`, and one line in the enum of commands.
  `main` only sets up logging, parses and dispatches. The work is in the phase's library crate.
- The first **build** session to start creates the skeleton in a small PR of its own, by default
  P02. It first messages the others (P03, P04, P05, P07) and starts only if nobody has claimed it.
- That PR also adds the helper for results files: command line, commit, `dirty` and machine, in the
  types of `motion_formats::results`. It is a library crate, `crates/motion-provenance` **(call)**,
  because P05's bench is a Python script and wraps these functions. The command line is that of the
  process (`std::env::args`), so in Python it is Python's. Outside a git checkout, or without `git`,
  the functions return a typed error and never panic.

## 5. The human body

`bodies/human.body.ron`, about 1.75 m tall and 69.9 kg, in the T-pose. The character faces +Z with Y
up, so **left is +X**. The table gives the left side; the right side has the mirrored x.

| Part | Shape (m) | Mass (kg) | Centre (m) | Role |
|---|---|---|---|---|
| `pelvis` | box, half 0.14 × 0.09 × 0.09 | 7.8 | 0, 0.97, 0 | `Pelvis` |
| `chest` | capsule Y, half 0.12, radius 0.13 | 22.6 | 0, 1.27, 0 | `Chest` |
| `head` | ball, radius 0.11 | 4.9 | 0, 1.64, 0.02 | `Head` |
| `left_upper_arm` | capsule X, half 0.095, radius 0.045 | 1.9 | 0.33, 1.42, 0 | |
| `left_forearm` | capsule X, half 0.09, radius 0.038 | 1.13 | 0.603, 1.42, 0 | |
| `left_hand` | ball, radius 0.045 | 0.43 | 0.788, 1.42, 0 | `Striker` |
| `left_thigh` | capsule Y, half 0.15, radius 0.065 | 9.9 | 0.09, 0.72, 0 | |
| `left_shin` | capsule Y, half 0.155, radius 0.05 | 3.0 | 0.09, 0.295, 0 | |
| `left_foot` | box, half 0.045 × 0.035 × 0.125 | 0.96 | 0.09, 0.035, 0.055 | `Foot` |

Friction is 0.8 for every part. The masses follow the usual shares of a man's segments, from memory
of de Leva's table (1996), and are not checked against the paper **(call)**: they matter only as a
plausible 70 kg.

| Joint | Parent, child | Anchor (m) | Axes and limits (degrees) | Stiffness | Max torque |
|---|---|---|---|---|---|
| `spine` | pelvis, chest | 0, 1.07, 0 | X −45…75, Y ±50, Z ±40 | 1000 | 200 |
| `neck` | chest, head | 0, 1.51, 0 | X ±50, Y ±70, Z ±40 | 100 | 50 |
| `left_shoulder` | chest, upper arm | 0.19, 1.42, 0 | X −170…80, Y −170…80, Z −130…100 | 400 | 100 |
| `left_elbow` | upper arm, forearm | 0.473, 1.42, 0 | Y −150…0 | 300 | 70 |
| `left_wrist` | forearm, hand | 0.743, 1.42, 0 | Y ±60, Z ±60 | 50 | 20 |
| `left_hip` | pelvis, thigh | 0.09, 0.93, 0 | X −120…30, Y ±45, Z ±45 | 500 | 200 |
| `left_knee` | thigh, shin | 0.09, 0.51, 0 | X 0…150 | 500 | 150 |
| `left_ankle` | shin, foot | 0.09, 0.08, 0 | X −30…50, Y ±30, Z ±30 | 400 | 90 |

- Together 32 axes. On the right side the limits about Y and Z change their sign and their ends;
  those about X stay. The file has them in rad. Damping is stiffness / 10 everywhere.
- **Signs:** the elbow bends the hand forward with negative angles on the left and positive ones on
  the right. The knee bends with positive X; a thigh swings forward with negative X.
- **The shoulder's limits are wide on purpose.** Rapier limits each axis for itself, and from the
  T-pose an arm raised to the front turns about all three (−90, −90, −90 for a punch with the thumb
  up). Limits per axis cannot describe a real shoulder there; tight ones would block normal poses.
  All poses of §4.2 still held as before with these limits. A learned policy can therefore reach
  unnatural shoulder poses, which its reward has to discourage (P10).
- **No forearm twist.** P03 measured on a real punch that the striking fist then ends at most 2.4 cm
  from the actor's, with peak speed 7.52 instead of 7.56 m/s, and needs no more axes.
- The names, joints and axes are fixed: P03's joint map uses them. The sizes, masses, gains and
  limits may be tuned in the build within the ACs and the tests of §8, not later without telling
  P03 and P08.
- The body cannot stand by itself: holding the rest pose on flat ground, it fell after about 1.4 s.
  That is expected; balance is what P09 trains.

**The body file has a small PR of its own, first in the build (call).** P03 needs it on `main` for
MP-03.5. It has the file and a test with the validator. Message the build session of P03 when that PR
opens and when it merges.

## 6. Design

`crates/motion-sim`, a library **(shown)**. It depends on `motion-formats`, `rapier3d` and
`thiserror`. No other crate of ours builds dolls.

| Module | Job |
|---|---|
| `settings` | the `PhysicsSettings` of G1, and putting settings into a `PhysicsWorld` |
| `ground` | a `Ground` as a collider |
| `doll` | a `Body` as rigid bodies, colliders and joints; reading part states, setting targets, joint gaps |
| `contacts` | Rapier's contacts as `episode::Contact` |
| `world` | `World`: one body in one scene, `Controls`, `step` |
| `run` | runs a scene to its end with a controller and a callback |
| `bench` | the measurement of `motion bench` |

### 6.1 Settings

- `settings::standard()` gives the settings of G1: 60 steps per second, gravity (0, −9.81, 0),
  impulse joints, 8 solver iterations. The other four keys take Rapier's defaults, read from
  `IntegrationParameters::default()` and not typed again.
- `rapier_version` and `features` are constants of the crate. A test compares them with what cargo
  resolved for the workspace (`cargo_metadata`), so they cannot go stale. The features are Rapier's
  defaults: `parallel` is not needed, since P05 runs many worlds side by side, and
  `enhanced-determinism` promises more than G3 asks and does not fully keep it (§3).
- `World::new` takes settings as an argument, so a policy's settings can be loaded and compared. It
  refuses, with the names of the keys, settings of another Rapier version or other features, and
  `Multibody` joints, which this phase does not build.

### 6.2 The doll

- One dynamic rigid body per part at the part's centre, one collider with the part's shape, mass and
  friction. Bodies never sleep: a sleeping doll would ignore new targets.
- One impulse joint per entry: translations and unlisted axes locked, the `frame` in both local
  frames, limits per axis (none for exactly ±π), and a `ForceBased` motor with the file's stiffness,
  damping and `max_torque`. The target starts at 0, the rest pose.
- Joined parts do not collide (the joint's `contacts_enabled(false)`); pairs of `no_contact` are left
  out by a filter for contact pairs.
- `Doll::insert(&mut PhysicsWorld, &Body, …)` can be called several times for one world: `bench`
  puts 9 and 30 dolls into one.
- **Joint gap:** the distance between the joint's anchor as carried by the parent and as carried by
  the child.

### 6.3 The world

```rust
World::new(body: &Body, scene: &Scene, settings: &PhysicsSettings, start: Option<&[PartState]>)
    -> Result<World, SimError>
world.start() -> &[PartState]           // for the episode's header
world.body(), world.settings(), world.steps_done()
world.step(&mut self, controls: &Controls, step: &mut episode::Step) -> Result<(), SimError>
world.max_joint_gap() -> f32

struct Controls {
    targets: Vec<Target>,               // one per axis, in the order of the axis list
    helper: HelperWrench,               // on the pelvis, zeros without a helper
    pushes: Vec<Push>,                  // part index, force in N, at the part's centre
}
Controls::rest(&Body) -> Controls       // all targets 0, no helper, no pushes
```

Names may change in the plan, behaviour may not.

- **Start.** With the pose `Rest` the world computes the start from `scene.md`: rest pose, turned by
  `yaw`, pelvis above `position`, raised by `height` on bumpy ground, at rest. With `Clip` the caller
  gives the state of every part (P03 has a function for it), already placed in the scene. A `Clip`
  without states, a `Rest` with them, a wrong number of them or a number that is not finite is a
  typed error. The world opens no files.
- **A step** checks the controls, sets the motor targets, applies helper and pushes as forces for
  this step only, steps Rapier once, and fills `step`: its number, parts, targets as used, helper,
  contacts. `rewards` is emptied; the caller adds its own. The buffers of `step` are reused, so a
  step does not allocate once they have grown.
- **What the world does not do by itself (shown):** it applies neither `scene.shoves` nor
  `scene.helper` nor clips. P08 turns them into `Controls`. Until then a scene with shoves or a
  helper runs without them, so `World::new` logs a warning for each **(call)**.
- **Errors and broken simulations.** A wrong number of targets, a push on a missing part, or a
  control that is not finite is a typed error, and nothing is stepped. A simulation that goes
  non-finite by itself is no error: the step holds the values, as the episode contract wants, and
  the caller ends the episode.
- The world does not end at `scene.steps`; the caller or `run` does.
- `World` is `Send`, owned by its caller, without global or thread-local state (P05).
- **No reset in place (call).** A new episode builds a new `World`, because of Rapier issue #1053.
  Building one took 0.02 ms with a bumpy ground of 10 m and 0.15 ms with 40 m, about as long as one
  step (0.13 ms).

**The header** of an episode is made by the caller, who knows controller, commit, clip hashes and
rewards; body, settings and start come from the world.

### 6.4 Contacts

- Read from `solver_manifolds()`, only points with an impulse above 0. Impulses of one manifold stay
  separate contacts.
- **`point` is where the point of contact is at the end of the step:** Rapier 0.36.1 keeps it in the
  part's own frame, and it is carried to the part's pose after the step. For two parts, the point
  of the part with the lower index is taken.
- The normal is turned so that it points from `other` to `part`. Rapier gives the impulse as the
  total over the step (since 0.35.2).
- The order of the contacts is by part, then by `other` with `Ground` first, then as Rapier lists
  them, so that two runs compare equal **(call)**.

### 6.5 The ground

- `Flat`: Rapier's half-space at `y = 0`.
- `Bumpy`: a heightfield from `ground::heights`, rows along z and columns along x, scaled to `size`.
  There is nothing beyond its edge: whoever writes a scene makes `size` large enough for the way.

### 6.6 Running a scene

`run::run_scene(&mut World, steps, controller, on_step)` calls `controller(&World, &mut Controls)`
before each step and `on_step(&Step)` after it. `on_step` may stop the run. It is the loop of option
A for callers without needs of their own: the tests here, and later P08's source for `motion
measure`. A recorder is called from `on_step`; the crate does not depend on P04.

### 6.7 `motion bench`

```text
motion bench --out docs/results/doll-step-time.json [--dolls 1,9,30] [--steps 600]
```

- All dolls are in **one** world **(shown)**, as in a game: 2.5 m apart on bumpy ground of ±5 cm,
  holding the rest pose, pushed once at the start, so that they fall and lie on the bumps.
- After 60 steps that do not count, it times `steps` steps with all that `world.step` does except
  filling the record **(call)**. The values are `step_time_median` and `step_time_p99` in ms, with
  the conditions `dolls` and `build` (`release` or `debug`).
- It writes a results file without a `question`, with the settings of §6.1 and the seed of the
  ground. An existing `--out` is not overwritten.
- The numbers depend on what else the machine does. The PR that commits them says which machine it
  was and that nothing else ran. It is a small PR after the build, since the file names a commit.

## 7. Interfaces for other phases

| Phase | Uses |
|---|---|
| P03 | `bodies/human.body.ron`: names, joints, axes, sizes. Gives the start states for the pose `Clip` |
| P04 | gets `&episode::Step` from the loop of the caller; nothing of `motion-sim` |
| P05 | `World` inside P09's environment; `motion-provenance` for its bench |
| P07 | contacts with the point at the end of the step (§6.4) |
| P08 | `Controls` for clip targets, helper and shoves; `run_scene` |
| P09, P10 | `World`, built anew for each episode from a randomised `Body` and `Scene` |

**Contracts used:** body, scene, episode, results, `angles`, `ground`. **Contract changes needed:**
none.

**Agreements with other sessions,** for the ledger: the command line (P03, P04, P07) and its helper
(P05); the step handed over by reference, with P04's crate unknown to `motion-sim` (P04); the point
of a contact at the end of the step (P07); the start pose `Clip` given from outside, and the body
file early (P03); decision numbers are 5 plus the phase's number (P07).

## 8. How each criterion is proven

| AC | Tests |
|---|---|
| MP-02.1 | The example doll and the human: as many bodies, colliders and joints as the file has entries; mass, friction, anchor, limits, gains and torque limit read back from Rapier; locked axes do not turn; a motor holds a target measured with `joint_angles`, also with a `frame`; a load above `max_torque` moves the joint and one below does not; parts of `no_contact` pass through each other |
| MP-02.2 | The file loads; 15 parts, 68 to 72 kg; left and right mirror each other; the lowest point is at y = 0; the rest pose in the air has no contacts; every pose of §4.2 but the overhead one raised to the front settles within 15° of its target, with the limits on, and comes back to within 8° of where it settled after a push (the punch across the body settled 11° off in the probe, the others at most 5°) |
| MP-02.3 | The settings in the `PhysicsWorld` are those of G1; a ball falls as far in 60 steps as in 1 s; a ball rests on the flat ground; on the bumpy one rays hit the heights of `ground::heights`, tested at points where x and z differ |
| MP-02.4 | A scene with pushes and changing targets runs twice; every float of every `Step` has the same bits. Also with another world stepped in between, and on another thread |
| MP-02.5 | Below |
| MP-02.6 | The binary runs with few steps and writes a file that `results::load` accepts, with values for 1, 9 and 30 dolls |

**MP-02.5 in detail (call).** The body is the human, holding its rest pose, on a bumpy ground of
±5 cm with cells of 0.25 m, pushed by 40 N·s at the chest so that it falls. It runs 600 steps on 3
grounds with 10 directions each. Every step of every run gives one number, the largest gap of its 14
joints; the 99th percentile is taken over all of them, for each ground on its own. This is stricter
than taking all joints together, which gave 1.5 to 2.5 mm in the probe.

In the probe, 30 dolls on each of five grounds gave 4.4 to 8.7 mm and no non-finite value. Single
steps reached 64 mm, at hard landings; the AC does not limit them, and the PR reports the maximum.

## 9. Risks

| Risk | Handling |
|---|---|
| The joint gap passes with little room (8.7 of 10 mm) | The wrist is the worst joint. The build may tune the body (§5), never the limit. More solver iterations would need a decision (G1) |
| A few steps have gaps of 5 cm, which shows in a video | Reported in the PR. Learned or tracked motion lands less hard; P08 sees whether it matters |
| Motions with an arm raised high to the front | Known limit of the T-pose (§4.2); P08 checks its clips for it |
| Rapier's limits measure several bent axes differently from the motors | `body.md` says so; the poses of §4.2 are tested with the limits on |
| Two builds start the command line at once | The rule of §4.3: message first, then claim |
| Step times from a busy machine | §6.7 |
| Falling dolls take long in a debug build | Rapier is compiled optimised in the dev profile already; if MP-02.5 still takes over a minute in CI, the plan runs the grounds as separate tests in parallel, with the same number of steps |

## 10. Review Focus

The inputs most likely to break this phase:

- A joint with a `frame`, on one axis and on two; limits of exactly ±π; a motor with stiffness 0, or
  `max_torque` 0; a body with one part and no joints.
- A joint whose child stands before its parent in the file; joints not in the order of the parts.
- `yaw` together with a `position` on bumpy ground: the pelvis is above `position`, not the origin
  of the body.
- A swapped x and z in the heightfield: invisible on random bumps unless a test looks for it.
- Contacts when Rapier merges them; between two parts; with the normal of the wrong sign; an impulse
  read from `manifolds()`, which is 0.
- Forces that stay on a body after their step; a helper of zeros after one that was not.
- `step` given a buffer of another body, or one with old rewards and contacts in it.
- A target of NaN; a push on a part that is not there; a start state with NaN.
- A world dropped and built again many times; two worlds stepped in turn.
- `bench` in a folder without git, on a path that exists, with `--dolls 0`.

## 11. Left to the plan

The order of tasks after the body file and the command line, the exact Rust names, how the tests are
split into files, and the variants of `SimError`.
