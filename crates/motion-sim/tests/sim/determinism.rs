//! The same inputs give the same episode, bit for bit (G3).

use std::ops::ControlFlow;

use motion_formats::body::Body;
use motion_formats::episode::{EndReason, EpisodeReader, EpisodeWriter, PartState, Step, Target};
use motion_formats::scene::{Pose, Scene, Shove};
use motion_sim::run::run_scene;
use motion_sim::world::empty_step;
use motion_sim::{Controls, Push, World, settings};

use crate::support::{
    BUMPY, FLAT, clip_scene, floats, header, human, part_index, scene, state_floats, world,
};

const STEPS: u32 = 300;

/// The human on bumps, turned and away from the origin, pushed at two steps.
fn pushed_scene(second_push: u32) -> Scene {
    let mut scene = scene(BUMPY);
    scene.start.position = [0.5, -1.0];
    scene.start.yaw = 0.7;
    scene.shoves = Some(vec![
        shove("chest", 20, [900.0, 0.0, 600.0]),
        shove("pelvis", second_push, [-700.0, 300.0, 500.0]),
    ]);
    scene
}

fn shove(part: &str, start_step: u32, force: [f32; 3]) -> Shove {
    Shove {
        part: part.to_owned(),
        start_step,
        steps: 1,
        force,
    }
}

/// The pushes the scene asks for in a step.
fn pushes(body: &Body, scene: &Scene, step: u32) -> Vec<Push> {
    let shoves = scene.shoves.iter().flatten();
    shoves
        .filter(|s| (s.start_step..s.start_step + s.steps).contains(&step))
        .map(|s| Push {
            part: part_index(body, &s.part),
            force: s.force,
        })
        .collect()
}

/// Targets that swing through half the range of every axis, each axis at its own pace.
fn swinging(body: &Body, step: u32) -> Vec<Target> {
    let time = f32::from(u16::try_from(step).expect("a short run")) / 60.0;
    let axes = body.joints.iter().flat_map(|joint| &joint.axes);
    axes.zip(1_u8..)
        .map(|(axis, number)| {
            let (min, max) = (axis.limits.min, axis.limits.max);
            let pace = 1.0 + 0.2 * f32::from(number);
            let reach = 0.25 * (max - min);
            Target {
                angle: f32::midpoint(min, max) + reach * (pace * time).sin(),
                velocity: reach * pace * (pace * time).cos(),
            }
        })
        .collect()
}

/// Sets what drives the body in the next step of the world.
fn drive(world: &World, scene: &Scene, controls: &mut Controls) {
    controls.targets = swinging(world.body(), world.steps_done());
    controls.pushes = pushes(world.body(), scene, world.steps_done());
}

/// Runs the world and returns its steps. `before_step` is called before each of them.
fn record(
    mut world: World,
    steps: u32,
    mut before_step: impl FnMut(&World, &mut Controls),
) -> Vec<Step> {
    let mut out = Vec::new();
    let end = run_scene(&mut world, steps, &mut before_step, |step| {
        out.push(step.clone());
        ControlFlow::Continue(())
    });
    assert_eq!(end.expect("a run"), EndReason::Finished);
    assert_eq!(out.len(), usize::try_from(steps).expect("a short run"));
    out
}

/// Runs the human in the scene, which starts in the rest pose.
fn run_human(scene: &Scene, steps: u32) -> Vec<Step> {
    record(world(&human(), scene), steps, |world, controls| {
        drive(world, scene, controls);
    })
}

fn bits(numbers: &[f32]) -> Vec<u32> {
    numbers.iter().map(|n| n.to_bits()).collect()
}

/// Whether two steps are the same in every number, every float by its bits.
fn is_same(a: &Step, b: &Step) -> bool {
    // `==` compares the indices, and takes 0 and -0 for equal.
    a == b && bits(&floats(a)) == bits(&floats(b))
}

fn assert_same(found: &[Step], wanted: &[Step]) {
    assert_eq!(found.len(), wanted.len());
    let other = found.iter().zip(wanted).position(|(a, b)| !is_same(a, b));
    assert_eq!(other, None, "the first step that differs");
}

// AC: MP-02.4
#[test]
fn the_same_scene_twice_is_the_same_bit_for_bit() {
    let scene = pushed_scene(100);
    let first = run_human(&scene, STEPS);
    let on_the_ground = first.iter().filter(|step| !step.contacts.is_empty());
    assert!(on_the_ground.count() > 100, "the body touches the ground");
    assert_same(&run_human(&scene, STEPS), &first);
}

// AC: MP-02.4
#[test]
fn a_world_stepped_in_between_changes_nothing() {
    let scene = pushed_scene(100);
    let alone = run_human(&scene, STEPS);
    let body = human();
    let mut other = world(&body, &self::scene(FLAT));
    let mut other_controls = Controls::rest(&body);
    other_controls.helper.force = [30.0, 0.0, 0.0];
    let mut buffer = empty_step();
    let in_turn = record(world(&body, &scene), STEPS, |world, controls| {
        other.step(&other_controls, &mut buffer).expect("a step");
        drive(world, &scene, controls);
    });
    assert_eq!(other.steps_done(), STEPS);
    assert_same(&in_turn, &alone);
}

// AC: MP-02.4
#[test]
fn another_thread_changes_nothing() {
    let scene = pushed_scene(100);
    let here = run_human(&scene, STEPS);
    let there = std::thread::scope(|threads| {
        let run = threads.spawn(|| run_human(&scene, STEPS));
        run.join().expect("the run on the other thread")
    });
    assert_same(&there, &here);
}

// AC: MP-02.4
#[test]
fn another_push_changes_the_states() {
    let scene = pushed_scene(100);
    let mut other = scene.clone();
    let shoves = other.shoves.as_mut().expect("the scene has shoves");
    shoves[1].force[0] += 1.0;
    let (first, second) = (run_human(&scene, STEPS), run_human(&other, STEPS));
    assert_same(&second[..100], &first[..100]);
    for (a, b) in first.iter().zip(&second).skip(100) {
        assert!(!is_same(a, b), "step {} is the same", a.step);
    }
}

/// Runs the scene, writes it as an episode, and runs it again from nothing but the file.
fn assert_replays(scene: &Scene, start: Option<&[PartState]>) {
    let world = World::new(&human(), scene, &settings::standard(), start).expect("a valid start");
    let header = header(&world, scene);
    let steps = record(world, 100, |world, controls| drive(world, scene, controls));
    let mut writer = EpisodeWriter::new(Vec::new(), &header).expect("a valid header");
    for step in &steps {
        writer.step(step).expect("a valid step");
    }
    let file = writer.finish(EndReason::Finished).expect("a whole episode");

    let mut reader = EpisodeReader::new(file.as_slice()).expect("a valid header");
    let read: Vec<Step> = reader.by_ref().collect::<Result<_, _>>().expect("steps");
    assert_eq!(reader.end().map(|end| end.steps), Some(100));
    assert_same(&read, &steps);
    let header = reader.header();
    let start = match header.scene.start.pose {
        Pose::Rest => None,
        Pose::Clip => Some(header.start.as_slice()),
    };
    let again = World::new(&header.body, &header.scene, &header.physics, start)
        .expect("the header makes a world");
    assert_eq!(
        bits(&state_floats(again.start())),
        bits(&state_floats(&header.start))
    );
    let mut recorded = read.iter();
    let replayed = record(again, 100, |world, controls| {
        let step = recorded.next().expect("a recorded step");
        controls.targets.clone_from(&step.targets);
        controls.helper = step.helper;
        controls.pushes = pushes(world.body(), &header.scene, step.step);
    });
    assert_same(&replayed, &read);
}

// AC: MP-02.4
#[test]
fn an_episode_from_the_rest_pose_replays_from_its_file() {
    assert_replays(&pushed_scene(60), None);
}

// AC: MP-02.4
#[test]
fn an_episode_from_the_middle_of_a_fall_replays_from_its_file() {
    let from_rest = pushed_scene(60);
    let falling = run_human(&from_rest, 50).pop().expect("the last step");
    let pelvis = falling.parts[part_index(&human(), "pelvis")];
    assert!(pelvis.velocity[1] < -0.3, "the body falls: {pelvis:?}");
    let scene = Scene {
        ground: from_rest.ground,
        shoves: from_rest.shoves,
        ..clip_scene()
    };
    assert_replays(&scene, Some(&falling.parts));
}
