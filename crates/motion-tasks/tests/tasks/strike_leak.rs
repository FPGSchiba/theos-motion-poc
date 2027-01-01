//! Nothing gives a strike away before its notice: two episodes that differ only in a strike to come are
//! equal in bits until it is told. The clips are synthetic, but for the test that is ignored without the
//! real ones.

use motion_drive::Stage;
use motion_env::Outcome;
use motion_tasks::strike::files::Files;
use motion_tasks::strike::schedule::Planned;

use crate::imitation_episode::wave;
use crate::strike_episode::{buffers, env};
use crate::strike_files::real;
use crate::strike_schedule::{files, laid_over, planned};
use crate::synthetic::walk_scene;

/// The length of the episodes, in steps.
const STEPS: u32 = 400;
/// How many numbers of an observation come before those of the strike.
const SHARED: usize = 183;

/// The bits of what the environment wrote last.
struct Frame {
    observation: Vec<u32>,
    rewards: Vec<u32>,
}

/// What the episode of `stage` with `strikes` gives up to the observation before step `last`: the frame at
/// place `n` has the observation before step `n` and the rewards of the step before.
fn frames(stage: Stage, strikes: &[Planned], last: u32) -> Vec<Frame> {
    let bits = |numbers: &[f32]| numbers.iter().map(|x| x.to_bits()).collect();
    let mut env = env(1, |_| ());
    let mut buffers = buffers();
    env.reset_to_plan(stage, strikes.to_vec(), &mut buffers.observation)
        .expect("reset");
    let mut frames = vec![Frame {
        observation: bits(&buffers.observation),
        rewards: Vec::new(),
    }];
    for step in 0..last {
        let action = wave(u8::try_from(step % 7).expect("below 7"));
        let outcome = buffers.step(&mut env, &action);
        assert_eq!(outcome == Outcome::Running, step + 1 < STEPS, "step {step}");
        frames.push(Frame {
            observation: bits(&buffers.observation),
            rewards: bits(&buffers.rewards),
        });
    }
    frames
}

/// Episodes with the strikes `one` and `other` are equal until the first strike that only `one` has is
/// told, and the clip shows it only at the end of the step `due - 5` of that strike.
fn check(files: &Files, one: &[Planned], other: &[Planned]) {
    let new = one.iter().find(|strike| !other.contains(strike));
    let new = new.expect("the episodes differ");
    let told = usize::try_from(new.told_from()).expect("a step");
    let [a, b] = [one, other].map(|strikes| {
        let stage = laid_over(walk_scene(), files, strikes, STEPS);
        frames(stage, strikes, new.due)
    });
    for (step, (a, b)) in a.iter().zip(&b).enumerate() {
        // The rewards that come with the first notice are of the step before it.
        if step <= told {
            assert_eq!(a.rewards, b.rewards, "the rewards before step {step}");
        }
        if step < told {
            assert_eq!(a.observation, b.observation, "before step {step}");
        }
    }
    assert_ne!(a[told].observation[SHARED..], b[told].observation[SHARED..]);
    let moved = a
        .iter()
        .zip(&b)
        .position(|(a, b)| a.observation[..SHARED] != b.observation[..SHARED]);
    let moved = moved.expect("the clip moves for the strike");
    assert!(moved > told, "seen before step {moved}, told before {told}");
    // The hold ends with step `due - 5`, where the central difference sees the first of the movement.
    assert_eq!(moved, usize::try_from(new.due - 5).expect("a step"));
}

/// Every way in which two episodes can differ in a strike to come.
fn check_all(files: &Files) {
    let strike = |due, notice| planned(due, notice, [0.1, -0.1, 0.05]);
    for notice in [7, 36] {
        // The first strike, the second after an equal first one, and one that comes or not.
        for (one, other) in [
            (vec![strike(120, notice)], vec![strike(160, notice)]),
            (
                vec![strike(90, 7), strike(220, notice)],
                vec![strike(90, 7), strike(260, notice)],
            ),
            (vec![strike(120, notice)], vec![]),
            (
                vec![strike(90, 7), strike(220, notice)],
                vec![strike(90, 7)],
            ),
            // The shortest pause: the guard has just reached its full weight.
            (
                vec![strike(90, 7), strike(90 + 62 + notice, notice)],
                vec![strike(90, 7), strike(240, notice)],
            ),
        ] {
            check(files, &one, &other);
        }
    }
}

// AC: MP-12.1
#[test]
fn nothing_gives_a_strike_away_before_its_notice() {
    check_all(&files());
}

// AC: MP-12.1
#[test]
#[ignore = "needs data"]
fn nothing_gives_a_strike_away_with_the_real_clips() {
    check_all(&real().0);
}

// AC: MP-12.1
#[test]
fn the_last_guard_is_still_in_the_final_observation() {
    for strikes in [vec![], vec![planned(120, 7, [0.1, -0.1, 0.05])]] {
        let stage = laid_over(walk_scene(), &files(), &strikes, STEPS);
        // The same episode with a guard that goes on long after its end.
        let mut longer = stage.clone();
        let clips = longer.scene.clips.as_mut().expect("clips");
        assert_eq!(clips.len(), strikes.len() + 2, "the walk and the guards");
        let guard = clips.last_mut().and_then(|clip| clip.hold.as_mut());
        guard.expect("a guard").until_step += 100;
        let [ours, still] = [stage, longer].map(|stage| frames(stage, &strikes, STEPS));
        for (step, (a, b)) in ours.iter().zip(&still).enumerate() {
            assert_eq!(a.observation, b.observation, "before step {step}");
        }
    }
}
