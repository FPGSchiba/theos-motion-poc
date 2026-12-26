//! The committed config with the real walk (`motion fetch-clips`). The data folder is
//! `MOTION_DATA`, or `data` in the repository. Run with `--run-ignored only`.

use std::sync::Arc;

use motion_formats::episode::EndReason;
use motion_tasks::Range;
use motion_tasks::imitation::files::Files;
use motion_tasks::imitation::settings::Settings;
use motion_tasks::imitation::{Imitation, Task};

use crate::imitation::{Buffers, p08, same_as_p08, settings};
use crate::synthetic::root;

/// Level 1 of the committed config after `edit`, with the real files, held to their hashes.
fn real(edit: impl FnOnce(&mut Settings)) -> Imitation {
    let settings = settings(|s| {
        if let Some(data) = std::env::var_os("MOTION_DATA") {
            s.data = data.to_string_lossy().into_owned();
        }
        edit(s);
    });
    let files = Files::load(&settings, &root()).expect("the real files");
    // The task refuses a path that does not fit the ground.
    let task = Task::new(settings, 1, files).expect("the path fits");
    Imitation::new(Arc::new(task)).expect("an environment")
}

// AC: MP-10.1
#[test]
#[ignore = "needs data"]
fn the_real_walk_without_corrections_is_the_doll_of_p08() {
    let one = Range::new(1.0, 1.0);
    let mut env = real(|s| {
        s.episode_seconds = 10.0;
        s.friction = Range::new(0.8, 0.8);
        s.mass_scale = one;
        s.motor_scale = one;
    });
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 0);
    let played = p08(env.stage().expect("a stage"));
    let (reason, ending) = same_as_p08(&mut env, &mut buffers, &played);
    assert_eq!(played.episode.steps().len(), 600, "{reason:?} {ending:?}");
    assert_eq!(reason, EndReason::Finished);
}

// AC: MP-10.1
#[test]
#[ignore = "needs data"]
fn the_real_path_keeps_4_m_to_the_edge_wherever_it_begins() {
    let mut env = real(|_| ());
    let mut buffers = Buffers::new();
    for seed in 0..50 {
        buffers.reset(&mut env, seed);
        let driver = env.driver().expect("a driver");
        let furthest = (0..=1200)
            .map(|n| {
                let [x, _, z] = driver.track().pose_held(f64::from(n) / 60.0).root.position;
                x.abs().max(z.abs())
            })
            .fold(0.0, f32::max);
        assert!(furthest <= 20.0, "seed {seed}: {furthest} m");
    }
}
