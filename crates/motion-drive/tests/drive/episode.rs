//! Running a scene to an episode and its reference. Every clip and scene is synthetic.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use motion_clips::part_states;
use motion_drive::clips;
use motion_drive::episode::{self, CONTROLLER, OpenRecorder, Played, Setup};
use motion_drive::{DriveError, Stage, Track, helper};
use motion_formats::clip::Clip;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{ClipHash, EndReason, EpisodeReader, EpisodeWriter, Header, Step};
use motion_formats::ground::Ground;
use motion_formats::kinematics::part_poses;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{Scene, Shove};
use motion_metrics::{
    BrokenAt, Episode, FallRule, Input, PartPose, Reference, StrikeMode, Totals, first_broken,
};
use motion_record::{FileRecorder, RecordError, Recorder};
use motion_sim::settings::standard;

use crate::stages::{STEP, time, track_of};
use crate::synthetic::{Data, WALK_FILE, human, punch, root, walk, walk_scene};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn scene(steps: u32) -> Scene {
    Scene {
        steps,
        ..walk_scene()
    }
}

fn bumpy(size: f32) -> Ground {
    Ground::Bumpy {
        friction: 0.8,
        height: 0.05,
        cell: 0.25,
        size,
        seed: 3,
    }
}

/// `scene` with `clip` as its base, read from files.
fn load(scene: Scene, clip: &Clip) -> (Data, Stage) {
    let data = Data::holding(&[(WALK_FILE, clip)]);
    let stage = Stage::of_scene(scene, &root(), data.path()).expect("a stage");
    (data, stage)
}

fn setup(settings: &PhysicsSettings) -> Setup<'_> {
    Setup {
        settings,
        commit: COMMIT,
        conditions: None,
    }
}

fn run(stage: &Stage) -> Played {
    episode::run(stage, &setup(&standard()), None).expect("an episode")
}

fn run_walk(scene: Scene) -> Played {
    run(&load(scene, &walk(&human())).1)
}

/// The episode as the bytes of its file: equal bytes are equal bits.
fn bytes(episode: &Episode) -> Vec<u8> {
    let mut writer = EpisodeWriter::new(Vec::new(), episode.header()).expect("a header");
    for step in episode.steps() {
        writer.step(step).expect("a step");
    }
    writer.finish(episode.end().reason).expect("an end")
}

fn chain(error: &(dyn std::error::Error + 'static)) -> String {
    std::iter::successors(Some(error), |e| e.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

#[test]
fn the_header_says_what_ran_and_where_it_started() {
    let mut scene = scene(3);
    scene.ground = bumpy(20.0);
    let (_data, stage) = load(scene, &walk(&human()));
    let mut settings = standard();
    settings.solver_iterations = 5;
    let conditions = Conditions::new(BTreeMap::from([(
        "max_up_force".to_owned(),
        ConditionValue::Number(500.0),
    )]));
    let setup = Setup {
        conditions: Some(conditions.clone()),
        ..setup(&settings)
    };
    let played = episode::run(&stage, &setup, None).expect("an episode");
    let header = played.episode.header();
    assert_eq!(CONTROLLER, "clip motors and helper, no learning");
    assert_eq!(header.controller, CONTROLLER);
    assert_eq!(header.body, stage.body);
    assert_eq!(header.scene, stage.scene);
    assert_eq!(header.clips.len(), 1);
    assert_eq!(header.clips[0].sha256, stage.clips[0].sha256);
    assert_eq!(header.physics, settings);
    assert_eq!(header.commit, COMMIT);
    assert_eq!(header.conditions, Some(conditions));
    assert_eq!(header.rewards, Vec::<String>::new());

    let level = part_states(&stage.body, &track_of(&stage).pose_held(0.0)).expect("states");
    assert_eq!(header.start.len(), level.len());
    for (got, want) in header.start.iter().zip(&level) {
        assert!((got.position[1] - want.position[1] - 0.05).abs() < 1e-6);
        assert_eq!(got.position[0], want.position[0]);
        assert_eq!(got.position[2], want.position[2]);
        assert_eq!(got.velocity, want.velocity);
        assert_eq!(got.angular_velocity, want.angular_velocity);
    }
}

// AC: MP-08.2
#[test]
fn the_wrench_of_a_recorded_step_is_that_of_the_states_before_it() {
    let (_data, stage) = load(scene(90), &walk(&human()));
    let episode = run(&stage).episode;
    let track = track_of(&stage);
    let settings = stage.scene.helper.as_ref().expect("a helper");
    let pelvis = stage.body.pelvis().expect("a pelvis");
    let steps = episode.steps();
    assert_eq!(steps.len(), 90);
    // At step 0 the doll is where the track is, above the hip height: nothing to do yet.
    assert!(
        steps[1..]
            .iter()
            .all(|s| s.helper.torque.iter().any(|t| t.abs() > 0.0))
    );
    let before = std::iter::once(&episode.header().start).chain(steps.iter().map(|s| &s.parts));
    for (step, states) in steps.iter().zip(before) {
        let goal = track.pose_held(f64::from(step.step) * STEP).root;
        let expected = helper::wrench(settings, &goal, &states[pelvis]);
        assert_eq!(step.helper, expected, "step {}", step.step);
        let targets = track.pose_held(time(step.step)).targets(&stage.body);
        assert_eq!(step.targets, targets, "step {}", step.step);
    }
}

/// The parts of the track of `stage` at the end of each of `steps` steps of `dt` s.
fn poses_at_step_ends(stage: &Stage, dt: f64, steps: u32) -> Vec<Option<Vec<PartPose>>> {
    let track = Track::new(stage, dt).expect("a track");
    (0..steps)
        .map(|step| {
            let pose = track.pose(f64::from(step + 1) * dt)?;
            let joints: Vec<[f32; 4]> = pose.joints.iter().map(|j| j.rotation).collect();
            let parts = part_poses(&stage.body, pose.root.position, pose.root.rotation, &joints);
            let place = |p: motion_formats::kinematics::PartPose| PartPose {
                position: p.position,
                rotation: p.rotation,
            };
            Some(parts.expect("one tree").into_iter().map(place).collect())
        })
        .collect()
}

#[test]
fn the_reference_is_the_clip_at_the_end_of_every_step_and_ends_with_it() {
    // A punch as the base lasts 1.2 s; the ground does not raise it.
    let mut scene = scene(150);
    scene.ground = bumpy(20.0);
    let (_data, stage) = load(scene, &punch(&human()));
    for (rate, with_pose) in [(60, 72), (120, 144)] {
        let settings = PhysicsSettings {
            steps_per_second: rate,
            ..standard()
        };
        let poses = poses_at_step_ends(&stage, 1.0 / f64::from(rate), 150);
        assert_eq!(poses.iter().filter(|p| p.is_some()).count(), with_pose);
        assert!(poses[with_pose - 1].is_some());
        let played = episode::run(&stage, &setup(&settings), None).expect("an episode");
        assert_eq!(played.reference, Some(Reference::new(poses)), "{rate}/s");
    }
}

#[test]
fn a_scene_without_clips_has_no_reference() {
    let mut scene = scene(3);
    scene.clips = None;
    scene.start.pose = motion_formats::scene::Pose::Rest;
    let (data, stage) = load(scene, &walk(&human()));
    let played = run(&stage);
    assert_eq!(played.reference, None);
    let again = episode::reference(played.episode.header(), data.path()).expect("no clips");
    assert_eq!(again, None);
}

#[test]
fn an_episode_is_finished_after_the_steps_of_the_scene() {
    let episode = run_walk(scene(60)).episode;
    assert_eq!(episode.end().reason, EndReason::Finished);
    assert_eq!(episode.end().steps, 60);
}

#[test]
fn an_episode_ends_with_the_step_of_the_fall() {
    let mut scene = scene(180);
    scene.helper = None;
    let episode = run_walk(scene).episode;
    let header = episode.header();
    let rule = FallRule::new(&header.body, &header.scene.ground).expect("a rule");
    let first = episode.steps().iter().position(|s| rule.is_fallen(s));
    assert_eq!(episode.end().reason, EndReason::Fell);
    assert!(episode.steps().len() < 180);
    assert_eq!(first, Some(episode.steps().len() - 1));
}

#[test]
fn an_episode_stops_at_the_first_step_that_is_not_finite() {
    // One huge shove is not enough: Rapier turns a velocity whose length overflows into 0. Two that
    // overlap add up to an infinite force, which it cannot hide.
    let shove = Shove {
        part: "chest".to_owned(),
        start_step: 10,
        steps: 1,
        force: [3e38, 0.0, 0.0],
    };
    let mut scene = scene(60);
    scene.shoves = Some(vec![shove.clone(), shove]);
    let played = run_walk(scene);
    let episode = &played.episode;
    assert_eq!(episode.end().reason, EndReason::Stopped);
    let last = episode.steps().last().expect("a step").step;
    assert_eq!(last, 10);
    assert_eq!(first_broken(episode), Some(BrokenAt::Step(last)));
    let input = Input {
        episode,
        strikes: StrikeMode::Search,
        reference: played.reference.as_ref(),
    };
    let measures = Totals::of(&input)
        .expect("a broken episode is no error")
        .measures(&Conditions::default())
        .expect("values");
    let broken = measures.iter().find(|m| m.name == "broken_episodes");
    assert!((broken.expect("the count").value - 1.0).abs() < f64::EPSILON);
}

#[test]
fn a_doll_that_walks_off_the_ground_is_no_error() {
    let mut scene = scene(180);
    scene.ground = bumpy(1.0);
    let episode = run_walk(scene).episode;
    let last = episode.steps().last().expect("a step");
    assert!(last.parts[0].position[2] > 0.5, "the doll left the ground");
    assert_ne!(episode.end().reason, EndReason::Stopped);
}

#[test]
fn two_runs_are_equal_bit_for_bit() {
    let mut scene = scene(120);
    scene.ground = bumpy(20.0);
    let (_data, stage) = load(scene, &walk(&human()));
    let (a, b) = (run(&stage), run(&stage));
    assert!(a.episode.steps().iter().any(|s| !s.contacts.is_empty()));
    assert_eq!(bytes(&a.episode), bytes(&b.episode));
    assert_eq!(a.reference, b.reference);
}

#[test]
fn a_recorder_gets_the_whole_episode_however_it_ends() {
    let mut falling = scene(180);
    falling.helper = None;
    for (scene, reason) in [(scene(30), EndReason::Finished), (falling, EndReason::Fell)] {
        let (data, stage) = load(scene, &walk(&human()));
        let path = data.path().join("run.episode.msgpack");
        let open = |header: &Header| -> Result<Box<dyn Recorder>, RecordError> {
            Ok(Box::new(FileRecorder::create(&path, header)?))
        };
        let played = episode::run(&stage, &setup(&standard()), Some(&open)).expect("an episode");
        let file = BufReader::new(File::open(&path).expect("the file"));
        let read = Episode::read(EpisodeReader::new(file).expect("a header")).expect("an episode");
        assert_eq!(read.end().reason, reason);
        assert_eq!(read.steps().last(), played.episode.steps().last());
        assert_eq!(bytes(&read), bytes(&played.episode));
        assert_eq!(bytes(&read), std::fs::read(&path).expect("the bytes"));
        assert_eq!(bytes(&read), bytes(&run(&stage).episode));
    }
}

/// A recorder that fails at `step`, or at the end.
struct Failing {
    step: u32,
}

fn failure() -> RecordError {
    RecordError::Viewer("the window is gone".into())
}

impl Recorder for Failing {
    fn step(&mut self, step: &Step) -> Result<(), RecordError> {
        if step.step == self.step {
            Err(failure())
        } else {
            Ok(())
        }
    }

    fn finish(self: Box<Self>, _reason: EndReason) -> Result<(), RecordError> {
        Err(failure())
    }
}

#[test]
fn an_error_of_the_recorder_is_returned() {
    let (_data, stage) = load(scene(5), &walk(&human()));
    let at = |step: u32| {
        move |_: &Header| -> Result<Box<dyn Recorder>, RecordError> {
            Ok(Box::new(Failing { step }))
        }
    };
    let (in_a_step, at_the_end) = (at(2), at(99));
    let when_opened = |_: &Header| -> Result<Box<dyn Recorder>, RecordError> { Err(failure()) };
    let all: [OpenRecorder<'_>; 3] = [&in_a_step, &at_the_end, &when_opened];
    for open in all {
        let error = episode::run(&stage, &setup(&standard()), Some(open)).expect_err("an error");
        assert!(matches!(error, DriveError::Recorder { .. }), "{error}");
        assert!(chain(&error).contains("the window is gone"), "{error}");
    }
}

#[test]
fn a_header_that_breaks_a_rule_is_refused_before_a_recorder_is_opened() {
    let (_data, stage) = load(scene(5), &walk(&human()));
    let open = |_: &Header| -> Result<Box<dyn Recorder>, RecordError> { Err(failure()) };
    let settings = standard();
    let setup = Setup {
        commit: "main",
        ..setup(&settings)
    };
    let error = episode::run(&stage, &setup, Some(&open)).expect_err("an error");
    assert!(chain(&error).contains("commit"), "{}", chain(&error));
}

#[test]
fn the_reference_of_a_header_is_that_of_the_run() {
    let mut scene = scene(120);
    scene.start.yaw = 0.5;
    // The fall ends the episode early, and the reference is still the same.
    scene.helper = None;
    let (data, stage) = load(scene, &walk(&human()));
    let played = run(&stage);
    let again = episode::reference(played.episode.header(), data.path()).expect("a reference");
    assert!(again.is_some());
    assert_eq!(again, played.reference);
}

#[test]
fn a_clip_that_is_not_the_one_of_the_episode_is_refused() {
    let (data, stage) = load(scene(3), &walk(&human()));
    let header = run(&stage).episode.header().clone();
    let path: PathBuf = data.path().join(WALK_FILE);
    let text = std::fs::read_to_string(&path).expect("the clip");
    // One is still a valid clip, the other is no JSON any more: the hash is looked at first.
    for (from, to) in [("synthetic walk", "synthetic talk"), ("{", "[")] {
        std::fs::write(&path, text.replacen(from, to, 1)).expect("written");
        let error = episode::reference(&header, data.path()).expect_err("another clip");
        assert!(matches!(error, DriveError::ClipChanged { .. }), "{error}");
        let text = error.to_string();
        assert!(text.contains("walk.clip.json"), "{text}");
        assert!(text.contains("sha256"), "{text}");
    }
    std::fs::remove_file(&path).expect("removed");
    let error = episode::reference(&header, data.path()).expect_err("no clip");
    assert!(matches!(error, DriveError::ClipMissing { .. }), "{error}");
}

#[test]
fn a_header_without_the_hash_of_its_clip_is_refused() {
    let (data, stage) = load(scene(3), &walk(&human()));
    let mut header = run(&stage).episode.header().clone();
    header.clips.clear();
    let error = episode::reference(&header, data.path()).expect_err("no hash");
    assert!(chain(&error).contains("clips"), "{}", chain(&error));
}

// AC: MP-10.1
#[test]
fn the_parts_of_a_run_give_what_a_run_records() {
    let (_data, stage) = load(scene(4), &walk(&human()));
    let settings = standard();
    let played = episode::run(&stage, &setup(&settings), None).expect("an episode");
    let (driver, world) = episode::set_up(&stage, &settings).expect("a driver and a world");
    let header = episode::header(&stage, &setup(&settings), world.start());
    assert_eq!(&header, played.episode.header());
    let reference = episode::reference_of(&stage, &driver).expect("a reference");
    assert_eq!(reference, played.reference);
    assert!(reference.is_some());
}

// AC: MP-10.1
#[test]
fn the_hash_of_a_clip_is_its_sha256_and_the_same_clips_load_again() {
    let digest = clips::sha256_hex(b"abc");
    assert_eq!(
        digest,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let (data, stage) = load(scene(3), &walk(&human()));
    let hashes: Vec<ClipHash> = stage
        .clips
        .iter()
        .map(|clip| ClipHash {
            sha256: clip.sha256.clone(),
        })
        .collect();
    let loaded = clips::load_same(&stage.scene, &stage.body, data.path(), &hashes).expect("same");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].sha256, hashes[0].sha256);
    let other = [ClipHash { sha256: digest }];
    let error =
        clips::load_same(&stage.scene, &stage.body, data.path(), &other).expect_err("changed");
    assert!(matches!(error, DriveError::ClipChanged { .. }), "{error}");
}
