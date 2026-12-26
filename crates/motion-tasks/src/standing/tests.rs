//! A push of the test's own on the next step: a broken simulation ends the episode as `Broken`,
//! with every number finite.
//!
//! Rapier does not turn a push of 1e30 N into NaN here: the pelvis holds still for some steps, then
//! the doll flies apart with finite states, and the 100 m rule ends the episode.

use motion_env::{Environment, Outcome};
use motion_formats::body;
use motion_metrics::is_broken;
use motion_sim::Push;

use super::settings::Settings;
use super::{Ending, Standing};

const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");
const CONFIG: &str = include_str!("../../../../configs/standing.toml");
const OBSERVATION: usize = 106;
const TERMS: usize = 7;
const AXES: usize = 32;

fn standing() -> Standing {
    let settings = Settings::from_training_config(CONFIG).expect("the settings are valid");
    let base = body::load(HUMAN).expect("the human body loads");
    Standing::new(settings, base).expect("the environment builds")
}

/// Resets, pushes the pelvis with `force` in the first step, and steps until the end or 600 steps.
/// Returns the outcomes; asserts that every number written is finite.
fn pushed(env: &mut Standing, force: [f32; 3]) -> Vec<Outcome> {
    let mut observation = vec![0.0; OBSERVATION];
    let mut rewards = vec![0.0; TERMS];
    env.reset(4, &mut observation).expect("reset");
    let pelvis = env.fixed.pelvis;
    env.extra_push = Some(Push {
        part: pelvis,
        force,
    });
    let mut outcomes = Vec::new();
    for _ in 0..600 {
        let outcome = env
            .step(&[0.0; AXES], &mut observation, &mut rewards)
            .expect("step");
        assert!(observation.iter().all(|x| x.is_finite()), "{observation:?}");
        assert!(rewards.iter().all(|x| x.is_finite()), "{rewards:?}");
        outcomes.push(outcome);
        if outcome != Outcome::Running {
            break;
        }
    }
    outcomes
}

// AC: MP-09.1
#[test]
fn a_push_of_1e30_newton_breaks_the_episode_with_finite_numbers() {
    let mut env = standing();
    let outcomes = pushed(&mut env, [1e30, 0.0, 0.0]);
    assert_eq!(outcomes.last(), Some(&Outcome::Terminated));
    // The distance ends it, not a number the metrics cannot read.
    assert!(far_but_finite(&env), "{:?}", env.last_step().parts);
    assert!(!is_broken(env.last_step()), "{:?}", env.last_step());
    assert_eq!(env.ending(), Some(Ending::Broken));
}

/// Whether every number of the last step's parts is finite and some part is beyond 100 m.
fn far_but_finite(env: &Standing) -> bool {
    let parts = &env.last_step().parts;
    let finite = parts.iter().all(|p| {
        p.position
            .iter()
            .chain(&p.rotation)
            .chain(&p.velocity)
            .chain(&p.angular_velocity)
            .all(|x| x.is_finite())
    });
    let far = parts.iter().any(|p| {
        let squared: f64 = p.position.iter().map(|x| f64::from(*x).powi(2)).sum();
        squared > 100.0 * 100.0
    });
    finite && far
}

// AC: MP-09.1
#[test]
fn a_push_that_carries_a_part_beyond_100_m_breaks_the_episode() {
    // The force is found here: the smallest power of two that ends the episode with finite states
    // and a part beyond 100 m.
    let mut force = 1e4_f32;
    let mut found = None;
    while force < 1e20 {
        let mut env = standing();
        let outcomes = pushed(&mut env, [force, 0.0, 0.0]);
        if outcomes.last() == Some(&Outcome::Terminated) && far_but_finite(&env) {
            found = Some((force, env.ending(), is_broken(env.last_step())));
            break;
        }
        force *= 2.0;
    }
    let (force, ending, unreadable) =
        found.expect("some force carries a part beyond 100 m with finite states");
    eprintln!("a push of {force} N carries a part beyond 100 m");
    assert!(
        !unreadable,
        "force {force} N: the step is broken by the metrics' rule, not the distance"
    );
    assert_eq!(ending, Some(Ending::Broken), "force {force} N");
}
