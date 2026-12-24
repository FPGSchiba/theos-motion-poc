//! Errors, panics and numbers that are not finite (MP-05.2).

use std::sync::Arc;

use crate::support::{Counter, Probe, Rig, Script, ScriptFn, probed, seed_number};
use std::sync::atomic::{AtomicBool, Ordering};

use motion_env::{Batch, BatchError, Cause, EnvError, Factory, Failure};

fn failure(error: BatchError) -> Failure {
    match error {
        BatchError::Failed(failure) => failure,
        other => Failure {
            env: usize::MAX,
            seed: 0,
            step: 0,
            cause: Cause::Error(EnvError::new(format!("not a failure: {other}"))),
        },
    }
}

fn started(
    script: ScriptFn,
    n: usize,
    threads: usize,
    probe: &Arc<Probe>,
) -> Result<Rig, BatchError> {
    let mut rig = Rig::new(Batch::new(probed(script, probe), n, threads)?);
    rig.reset(Some(3))?;
    Ok(rig)
}

fn error_at_3(env: usize, _: u64, step: u64) -> Script {
    if env == 2 && step == 3 {
        Script::Error
    } else {
        Script::Run
    }
}

fn panic_at_2(env: usize, _: u64, step: u64) -> Script {
    if env == 1 && step == 2 {
        Script::Panic
    } else {
        Script::Run
    }
}

fn nan_and_end(env: usize, _: u64, step: u64) -> Script {
    if env == 0 && step == 1 {
        Script::NanAndTerminate
    } else {
        Script::Run
    }
}

fn nan_reward(env: usize, _: u64, step: u64) -> Script {
    if env == 1 && step == 1 {
        Script::NanReward
    } else {
        Script::Run
    }
}

fn nan_observation(env: usize, _: u64, step: u64) -> Script {
    if env == 1 && step == 1 {
        Script::NanObservation
    } else {
        Script::Run
    }
}

fn reset_fails_in_episode_1(env: usize, resets: u64, step: u64) -> Script {
    match (env, resets, step) {
        (1, 2, 0) => Script::Error,
        (_, _, 1) => Script::Terminate,
        _ => Script::Run,
    }
}

fn two_and_five(env: usize, _: u64, step: u64) -> Script {
    if (env == 2 || env == 5) && step == 1 {
        Script::Error
    } else {
        Script::Run
    }
}

fn env_0_fails(env: usize, _: u64, step: u64) -> Script {
    if env == 0 && step == 1 {
        Script::Error
    } else {
        Script::Run
    }
}

fn fails_in_first_episode(env: usize, resets: u64, step: u64) -> Script {
    if env == 1 && resets == 1 && step == 2 {
        Script::Error
    } else {
        Script::Run
    }
}

// AC: MP-05.2
#[test]
fn an_error_names_environment_seed_and_step() {
    let mut rig = started(error_at_3, 4, 2, &Arc::default()).unwrap();
    rig.step(&[0.0; 4]).unwrap();
    rig.step(&[0.0; 4]).unwrap();
    let failed = failure(rig.step(&[0.0; 4]).unwrap_err());
    assert_eq!(failed.env, 2);
    assert_eq!(failed.seed, motion_env::episode_seed(3, 2, 0));
    assert_eq!(failed.step, 3);
    assert_eq!(failed.cause, Cause::Error(EnvError::new("scripted error")));
    let text = failed.to_string();
    assert!(
        text.contains("environment 2") && text.contains("step 3"),
        "{text}"
    );
    assert!(text.contains(&failed.seed.to_string()), "{text}");
}

// AC: MP-05.2
#[test]
fn a_panic_is_a_failure_and_not_a_panic() {
    let mut rig = started(panic_at_2, 3, 3, &Arc::default()).unwrap();
    rig.step(&[0.0; 3]).unwrap();
    let failed = failure(rig.step(&[0.0; 3]).unwrap_err());
    assert_eq!((failed.env, failed.step), (1, 2));
    assert_eq!(failed.cause, Cause::Panic("scripted panic".to_owned()));
}

// AC: MP-05.2
#[test]
fn a_nan_in_an_ending_step_is_a_failure() {
    let mut rig = started(nan_and_end, 2, 2, &Arc::default()).unwrap();
    let failed = failure(rig.step(&[0.0; 2]).unwrap_err());
    assert_eq!((failed.env, failed.step), (0, 1));
    assert_eq!(
        failed.cause,
        Cause::Observation {
            term: "state".to_owned(),
            component: "step".to_owned()
        }
    );
    assert!(failed.to_string().contains("`state`") && failed.to_string().contains("`step`"));
    assert_eq!(rig.finals, [0.0; 6]);
    assert_eq!(rig.final_row(0), [0.0; 3]);
}

// AC: MP-05.2
#[test]
fn a_nan_reward_names_its_term() {
    let mut rig = started(nan_reward, 2, 2, &Arc::default()).unwrap();
    let failed = failure(rig.step(&[0.0; 2]).unwrap_err());
    assert_eq!(failed.env, 1);
    assert_eq!(
        failed.cause,
        Cause::Reward {
            term: "alive".to_owned()
        }
    );
    let mut rig = started(nan_observation, 2, 1, &Arc::default()).unwrap();
    let failed = failure(rig.step(&[0.0; 2]).unwrap_err());
    assert!(matches!(failed.cause, Cause::Observation { .. }));
}

// AC: MP-05.2
#[test]
fn a_failure_in_the_automatic_reset_names_the_new_episode() {
    let mut rig = started(reset_fails_in_episode_1, 3, 2, &Arc::default()).unwrap();
    let failed = failure(rig.step(&[0.0; 3]).unwrap_err());
    assert_eq!(failed.env, 1);
    assert_eq!(failed.seed, motion_env::episode_seed(3, 1, 1));
    assert_eq!(failed.step, 0);
    assert_eq!(failed.cause, Cause::Error(EnvError::new("scripted error")));
}

// AC: MP-05.2
#[test]
fn the_lowest_environment_is_reported() {
    for _ in 0..20 {
        let mut rig = started(two_and_five, 8, 8, &Arc::default()).unwrap();
        assert_eq!(failure(rig.step(&[0.0; 8]).unwrap_err()).env, 2);
    }
}

// AC: MP-05.2
#[test]
fn every_environment_finishes_before_an_error() {
    let probe = Arc::new(Probe::default());
    let mut rig = started(env_0_fails, 16, 4, &probe).unwrap();
    assert_eq!(failure(rig.step(&[0.0; 16]).unwrap_err()).env, 0);
    assert_eq!(probe.steps(), 16);
}

// AC: MP-05.2
#[test]
fn step_after_a_failure_still_fails() {
    let mut rig = started(error_at_3, 4, 2, &Arc::default()).unwrap();
    rig.step(&[0.0; 4]).unwrap();
    rig.step(&[0.0; 4]).unwrap();
    let first = failure(rig.step(&[0.0; 4]).unwrap_err()).to_string();
    for _ in 0..2 {
        match rig.step(&[0.0; 4]) {
            Err(BatchError::StillFailed(text)) => assert_eq!(text, first),
            _ => assert_eq!("a batch that fails again", "something else"),
        }
    }
}

// AC: MP-05.2
#[test]
fn reset_after_a_failure_rebuilds_and_goes_on() {
    let probe = Arc::new(Probe::default());
    let mut rig = started(fails_in_first_episode, 3, 2, &probe).unwrap();
    rig.step(&[0.0; 3]).unwrap();
    assert!(rig.step(&[0.0; 3]).is_err());
    assert_eq!(probe.builds(), 3);
    rig.reset(None).unwrap();
    assert_eq!(probe.builds(), 6);
    assert_eq!(rig.batch.base_seed(), Some(3));
    for env in 0..3 {
        assert_eq!(rig.row(env)[0], seed_number(3, env, 1));
    }
    assert!(!rig.step(&[0.0; 3]).unwrap());
    assert_eq!(rig.row(1)[1], 1.0);
}

// AC: MP-05.2
#[test]
fn a_non_finite_action_steps_nothing() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let probe = Arc::new(Probe::default());
        let mut rig = started(crate::support::run, 4, 2, &probe).unwrap();
        let mut actions = [0.0_f32; 4];
        actions[2] = bad;
        match rig.step(&actions) {
            Err(BatchError::Action {
                env,
                term,
                component,
            }) => {
                assert_eq!((env, term.as_str(), component.as_str()), (2, "drive", "x"));
            }
            _ => assert_eq!("an action error", "something else"),
        }
        assert_eq!(probe.steps(), 0);
        assert!(!rig.step(&[0.0; 4]).unwrap());
        assert_eq!(rig.row(0)[1], 1.0);
    }
}

fn nan_in_first_reset(env: usize, resets: u64, step: u64) -> Script {
    if env == 1 && resets == 1 && step == 0 {
        Script::NanObservation
    } else {
        Script::Run
    }
}

fn nan_in_automatic_reset(env: usize, resets: u64, step: u64) -> Script {
    match (env, resets, step) {
        (1, 2, 0) => Script::NanObservation,
        (_, _, 1) => Script::Terminate,
        _ => Script::Run,
    }
}

fn nan_cause() -> Cause {
    Cause::Observation {
        term: "state".to_owned(),
        component: "step".to_owned(),
    }
}

// AC: MP-05.2
#[test]
fn a_nan_in_an_explicit_reset_is_a_failure() {
    let mut rig = Rig::new(Batch::new(probed(nan_in_first_reset, &Arc::default()), 3, 2).unwrap());
    let failed = failure(rig.reset(Some(3)).unwrap_err());
    assert_eq!((failed.env, failed.step), (1, 0));
    assert_eq!(failed.seed, motion_env::episode_seed(3, 1, 0));
    assert_eq!(failed.cause, nan_cause());
    assert!(matches!(
        rig.step(&[0.0; 3]),
        Err(BatchError::StillFailed(_))
    ));
}

// AC: MP-05.2
#[test]
fn a_nan_in_an_automatic_reset_is_a_failure() {
    let mut rig = started(nan_in_automatic_reset, 3, 2, &Arc::default()).unwrap();
    let failed = failure(rig.step(&[0.0; 3]).unwrap_err());
    assert_eq!((failed.env, failed.step), (1, 0));
    assert_eq!(failed.seed, motion_env::episode_seed(3, 1, 1));
    assert_eq!(failed.cause, nan_cause());
}

// AC: MP-05.2
#[test]
fn a_batch_whose_rebuild_fails_stays_failed() {
    let broken = Arc::new(AtomicBool::new(false));
    let factory: Factory = {
        let broken = Arc::clone(&broken);
        Box::new(move |index| {
            if broken.load(Ordering::SeqCst) && index == 1 {
                return Err(EnvError::new("cannot build"));
            }
            Ok(Box::new(Counter::new(index, error_at_3, Arc::default())))
        })
    };
    let mut rig = Rig::new(Batch::new(factory, 3, 2).unwrap());
    rig.reset(Some(3)).unwrap();
    rig.step(&[0.0; 3]).unwrap();
    rig.step(&[0.0; 3]).unwrap();
    let first = failure(rig.step(&[0.0; 3]).unwrap_err()).to_string();
    broken.store(true, Ordering::SeqCst);
    assert!(matches!(
        rig.reset(None),
        Err(BatchError::Build {
            env: 1,
            cause: Cause::Error(_)
        })
    ));
    match rig.step(&[0.0; 3]) {
        Err(BatchError::StillFailed(text)) => assert_eq!(text, first),
        _ => assert_eq!("a failed batch", "something else"),
    }
    broken.store(false, Ordering::SeqCst);
    rig.reset(None).unwrap();
    assert!(!rig.step(&[0.0; 3]).unwrap());
}
