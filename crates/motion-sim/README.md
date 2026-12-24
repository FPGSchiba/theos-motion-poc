# motion-sim

The physics of the motion proof of concept (phase P02): a body file becomes a doll in a Rapier
world. The human body itself is the file `bodies/human.body.ron`, tested in `tests/sim/human.rs`.

`World` is one body in one scene: `World::step` takes `Controls` (motor targets, helper, pushes) and
fills a step of the episode contract. The body starts as the scene says. `World::states` reads where
the parts are now, for controls that depend on it, such as a spring on the pelvis.

`doll::Doll` puts a body into a world and reads its parts back; `contacts` reads what the parts
touch; `settings` makes the world and `ground` its ground.

`run::run_scene` steps a world with a controller and hands out every step. `bench::run` times a
step with many dolls in one world, and `bench::percentile` sums up what was measured.

## Running an episode

```rust,ignore
let settings = motion_sim::settings::standard();
let mut world = World::new(&body, &scene, &settings, None)?;
let mut controls = Controls::rest(&body);
let mut step = motion_sim::world::empty_step();
for _ in 0..scene.steps {
    // set `controls.targets`, `controls.helper` and `controls.pushes` here
    world.step(&controls, &mut step)?;
    // `step` is a record of the episode contract; add your rewards and hand it on
}
```

`run::run_scene` is this loop for callers without needs of their own. Its controller gets the world
and can call `World::states` before every step.

## What the world leaves to its caller

- It applies neither the shoves nor the helper of a scene and plays no clips: whoever drives it turns
  them into `Controls` (P08). It logs a warning when a scene has shoves or a helper.
- It does not end at `scene.steps`, and it judges nothing. A broken simulation gives NaN, or absurd
  finite numbers; the caller ends the episode.
- A new episode needs a new `World`. There is no reset.
- The same build gives the same episode bit for bit on the same machine. Two different programs, or
  two machines, need not.
