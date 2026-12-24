# motion-sim

The physics of the motion proof of concept (phase P02): a body file becomes a doll in a Rapier
world. The human body itself is the file `bodies/human.body.ron`, tested in `tests/sim/human.rs`.

`World` is one body in one scene: `World::step` takes `Controls` (motor targets, helper, pushes) and
fills a step of the episode contract. The body starts as the scene says.

`doll::Doll` puts a body into a world and reads its parts back; `contacts` reads what the parts touch;
`settings` makes the world and `ground` its ground.

`run::run_scene` steps a world with a controller and hands out every step. `bench::run` times a step with many dolls in one world, and `bench::percentile`
sums up what was measured.
