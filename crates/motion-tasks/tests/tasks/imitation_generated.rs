//! The 40 generated scenes of R3 (spec §5.8, item 3). They change neither with a run nor with an
//! option, so their first and last are pinned.

use motion_formats::body::Body;
use motion_formats::ground::Ground;
use motion_formats::scene::{self, Scene, Shove};
use motion_metrics::check_scene_names;
use motion_tasks::imitation::{GENERATED, GENERATED_SEED, generated};
use motion_tasks::limits::LIMITS;
use motion_tasks::randomise::total_mass;

use crate::synthetic::{human, root};

fn base() -> Scene {
    let path = root().join("scenes/walk-shoves-1.scene.ron");
    scene::load(&std::fs::read_to_string(path).expect("the scene")).expect("a valid scene")
}

/// The generated scenes for `body`; there must be 40.
fn scenes(body: &Body) -> Vec<Scene> {
    let scenes = generated(&base(), body, 60).expect("the scenes");
    assert_eq!(scenes.len(), 40);
    scenes
}

fn ground_seed(scene: &Scene) -> u64 {
    match scene.ground {
        Ground::Bumpy { seed, .. } => seed,
        Ground::Flat { .. } => panic!("{} is flat", scene.name),
    }
}

fn shoves(scene: &Scene) -> &[Shove] {
    scene.shoves.as_ref().expect("shoves")
}

// AC: MP-10.3
#[test]
fn there_are_40_valid_scenes_the_same_every_time() {
    let body = human();
    let scenes = scenes(&body);
    assert_eq!(GENERATED, 40);
    assert_eq!(GENERATED_SEED, 9100);
    assert_eq!(scenes, self::scenes(&body));
    for scene in &scenes {
        scene::validate(scene).expect("a valid scene");
        scene::check_with_body(scene, &body).expect("a scene for the body");
    }
    let names: Vec<(&str, &str)> = scenes.iter().map(|s| (s.name.as_str(), "")).collect();
    check_scene_names(&names).expect("names for files");
    assert_eq!(names[0].0, "generated-shoves-01");
    assert_eq!(names[39].0, "generated-shoves-40");
}

// AC: MP-10.3
#[test]
fn every_ground_and_schedule_is_its_own_and_the_rest_is_the_base() {
    let base = base();
    let scenes = scenes(&human());
    for (place, scene) in scenes.iter().enumerate() {
        for other in &scenes[place + 1..] {
            assert_ne!(ground_seed(scene), ground_seed(other));
            assert_ne!(shoves(scene), shoves(other));
            assert_ne!(scene.seed, other.seed);
        }
        let mut same = scene.clone();
        same.name.clone_from(&base.name);
        same.seed = base.seed;
        same.shoves.clone_from(&base.shoves);
        if let Ground::Bumpy { seed, .. } = &mut same.ground {
            *seed = ground_seed(&base);
        }
        assert_eq!(same, base);
    }
}

// AC: MP-10.3
#[test]
fn the_shoves_keep_to_the_ranges_of_mp_09_1() {
    let body = human();
    let mass = total_mass(&body);
    for scene in &scenes(&body) {
        let mut last = 0;
        for shove in shoves(scene) {
            let [x, y, z] = shove.force.map(f64::from);
            let speed = x.hypot(z) * f64::from(shove.steps) / 60.0 / mass;
            let range = LIMITS.shove_speed;
            assert!(speed > range.low - 1e-4 && speed < range.high + 1e-4);
            assert!(y == 0.0 && shove.part == "chest" && shove.steps == 6);
            // A start is rounded down to its step, so a gap may miss its range by one step.
            let gap = f64::from(shove.start_step - last) / 60.0;
            assert!((2.98..=8.02).contains(&gap), "{}: {gap} s", scene.name);
            last = shove.start_step;
        }
    }
}

// AC: MP-10.3
#[test]
fn a_flat_base_and_no_steps_per_second_are_refused() {
    let flat = Scene {
        ground: Ground::Flat { friction: 0.8 },
        ..base()
    };
    let error = generated(&flat, &human(), 60).expect_err("refused");
    assert!(error.to_string().contains("ground"), "{error}");
    assert!(generated(&base(), &human(), 0).is_err());
}

// AC: MP-10.3
#[test]
fn the_first_and_the_last_scene_are_pinned() {
    // R3 is measured on these scenes; a change of the draws would change them unseen.
    let scenes = scenes(&human());
    let pinned = [
        (
            0,
            10_434_102_004_134_811_915_u64,
            462_u32,
            [-617.286_56, 0.0, 532.548_1_f64],
        ),
        (
            39,
            15_362_559_182_381_938_279,
            331,
            [-559.076_9, 0.0, -303.738_98],
        ),
    ];
    for (place, seed, start, force) in pinned {
        let scene = &scenes[place];
        let first = &shoves(scene)[0];
        assert_eq!(ground_seed(scene), seed);
        assert_eq!(first.start_step, start);
        for (found, expected) in first.force.iter().zip(force) {
            assert!((f64::from(*found) - expected).abs() < 1e-2, "{first:?}");
        }
    }
}
