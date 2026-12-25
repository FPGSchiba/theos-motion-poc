//! Reset, step, restarts and seeds of a batch (MP-05.2, MP-05.4).

use std::sync::Arc;

use crate::support::{Counter, Probe, Rig, Script, ScriptFn, probed, run, seed_number};
use motion_env::{Batch, BatchError, Cause, EnvError, Environment, Factory, Outcome};
use motion_formats::layout::Layout;
use motion_formats::physics::{JointKind, PhysicsSettings};

fn terminate_at_2(_: usize, _: u64, step: u64) -> Script {
    if step == 2 {
        Script::Terminate
    } else {
        Script::Run
    }
}

fn terminate_at_1(_: usize, _: u64, step: u64) -> Script {
    if step == 1 {
        Script::Terminate
    } else {
        Script::Run
    }
}

fn mixed(env: usize, _: u64, step: u64) -> Script {
    match (env, step) {
        (0, 1) => Script::Terminate,
        (1, 1) => Script::Truncate,
        _ => Script::Run,
    }
}

fn rig(script: ScriptFn, n: usize, threads: usize) -> Result<Rig, BatchError> {
    let factory = probed(script, &Arc::default());
    Ok(Rig::new(Batch::new(factory, n, threads)?))
}

// AC: MP-05.2
#[test]
fn an_ended_episode_restarts_in_the_same_step() {
    let mut rig = rig(terminate_at_2, 3, 2).unwrap();
    rig.reset(Some(7)).unwrap();
    assert!(!rig.step(&[0.5; 3]).unwrap());
    assert!(rig.step(&[0.25; 3]).unwrap());
    for env in 0..3 {
        let first = seed_number(7, env, 0);
        assert_eq!(rig.final_row(env), [first, 2.0, 0.25]);
        assert_eq!(rig.row(env), [seed_number(7, env, 1), 0.0, 0.0]);
    }
    assert_eq!(rig.terminated, [true; 3]);
    assert_eq!(rig.truncated, [false; 3]);
}

// AC: MP-05.2
#[test]
fn an_episode_that_ends_in_every_step() {
    let mut rig = rig(terminate_at_1, 1, 1).unwrap();
    rig.reset(Some(11)).unwrap();
    let mut seen = Vec::new();
    for call in 1..=5 {
        assert!(rig.step(&[0.0]).unwrap());
        let expected = seed_number(11, 0, call);
        assert_eq!(rig.row(0)[0], expected);
        seen.push(expected.to_bits());
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 5);
}

// AC: MP-05.2
#[test]
fn all_environments_end_in_the_same_step() {
    let mut rig = rig(terminate_at_1, 8, 4).unwrap();
    rig.reset(Some(1)).unwrap();
    assert!(rig.step(&[0.25; 8]).unwrap());
    assert_eq!(rig.terminated, [true; 8]);
    assert_eq!(rig.truncated, [false; 8]);
    for env in 0..8 {
        assert_eq!(rig.final_row(env), [seed_number(1, env, 0), 1.0, 0.25]);
        assert_eq!(rig.row(env), [seed_number(1, env, 1), 0.0, 0.0]);
    }
}

// AC: MP-05.2
#[test]
fn termination_and_truncation_are_told_apart() {
    let mut rig = rig(mixed, 3, 2).unwrap();
    rig.reset(Some(1)).unwrap();
    assert!(rig.step(&[0.5; 3]).unwrap());
    assert_eq!(rig.terminated, [true, false, false]);
    assert_eq!(rig.truncated, [false, true, false]);
    for env in [0, 1] {
        // An ended episode restarts, whichever way it ended.
        assert_eq!(rig.final_row(env), [seed_number(1, env, 0), 1.0, 0.5]);
        assert_eq!(rig.row(env), [seed_number(1, env, 1), 0.0, 0.0]);
    }
    assert_eq!(rig.final_row(2), [0.0; 3]);
    assert_eq!(rig.row(2), [seed_number(1, 2, 0), 1.0, 0.5]);
}

// AC: MP-05.2
#[test]
fn a_step_without_an_end_returns_false_and_leaves_the_final_rows() {
    let mut rig = rig(run, 3, 2).unwrap();
    rig.reset(Some(1)).unwrap();
    rig.finals.fill(9.0);
    assert!(!rig.step(&[0.0; 3]).unwrap());
    assert_eq!(rig.finals, [9.0; 9]);
    assert_eq!(rig.terminated, [false; 3]);
    assert_eq!(rig.row(1)[1], 1.0);
}

// AC: MP-05.2
#[test]
fn step_before_reset_is_an_error() {
    let mut rig = rig(run, 2, 1).unwrap();
    assert!(matches!(rig.step(&[0.0; 2]), Err(BatchError::NotReset)));
    assert!(matches!(rig.reset(None), Err(BatchError::NoSeed)));
    assert_eq!(rig.batch.base_seed(), None);
}

// AC: MP-05.2
#[test]
fn rewards_are_the_sum_of_the_terms() {
    let mut rig = rig(run, 2, 2).unwrap();
    rig.reset(Some(1)).unwrap();
    rig.step(&[0.5, -0.25]).unwrap();
    assert_eq!(rig.reward_terms, [1.0, -0.5, 1.0, 0.25]);
    assert_eq!(rig.rewards, [0.5, 1.25]);
    assert_eq!(rig.batch.reward_terms(), ["alive", "effort"]);
}

/// Every array of 200 steps (terminations and truncations of changing length), as bits.
fn record(
    n: usize,
    threads: usize,
    seed: u64,
    only: Option<usize>,
) -> Result<Vec<u64>, BatchError> {
    fn cut(env: usize, _: u64, step: u64) -> Script {
        if !step.is_multiple_of(3 + env as u64 % 5) {
            Script::Run
        } else if env % 3 == 1 {
            Script::Truncate
        } else {
            Script::Terminate
        }
    }
    let mut rig = rig(cut, n, threads)?;
    let mut bits = Vec::new();
    rig.reset(Some(seed))?;
    for t in 0..200_usize {
        let actions: Vec<f32> = (0..n)
            .map(|e| f32::from(u8::try_from((t * 3 + e * 7) % 200).unwrap_or(0)) / 100.0 - 1.0)
            .collect();
        rig.step(&actions)?;
        for env in (0..n).filter(|e| only.is_none_or(|o| o == *e)) {
            let rows = [rig.row(env), rig.final_row(env)].concat();
            bits.extend(rows.iter().map(|x| u64::from(x.to_bits())));
            bits.extend(rig.terms_row(env).iter().map(|x| u64::from(x.to_bits())));
            bits.push(rig.rewards[env].to_bits());
            bits.push(u64::from(rig.terminated[env]) + 2 * u64::from(rig.truncated[env]));
        }
    }
    Ok(bits)
}

// AC: MP-05.4
#[test]
fn the_same_seed_gives_the_same_bits() {
    let one = record(16, 1, 42, None).unwrap();
    assert_eq!(one, record(16, 8, 42, None).unwrap());
    assert_eq!(one, record(16, 8, 42, None).unwrap());
    assert_ne!(one, record(16, 1, 43, None).unwrap());
}

// AC: MP-05.4
#[test]
fn an_episode_does_not_depend_on_the_number_of_environments() {
    let small = record(4, 2, 5, Some(3)).unwrap();
    let large = record(64, 8, 5, Some(3)).unwrap();
    assert_eq!(small, large);
}

// AC: MP-05.4
#[test]
fn reset_without_a_seed_goes_on_with_the_next_episode() {
    let mut rig = rig(run, 3, 2).unwrap();
    rig.reset(Some(5)).unwrap();
    rig.reset(None).unwrap();
    assert_eq!(rig.batch.base_seed(), Some(5));
    for env in 0..3 {
        assert_eq!(rig.row(env)[0], seed_number(5, env, 1));
    }
    rig.reset(None).unwrap();
    assert_eq!(rig.row(2)[0], seed_number(5, 2, 2));
}

// AC: MP-05.4
#[test]
fn reset_with_a_seed_starts_again() {
    for seed in [0, 99, u64::MAX] {
        let mut rig = rig(run, 2, 2).unwrap();
        rig.reset(Some(seed)).unwrap();
        let first = rig.observations.clone();
        rig.step(&[0.5; 2]).unwrap();
        rig.reset(None).unwrap();
        assert_ne!(rig.observations, first);
        rig.reset(Some(seed)).unwrap();
        assert_eq!(rig.observations, first);
        assert_eq!(rig.batch.base_seed(), Some(seed));
    }
}

/// An environment that is a `Counter` apart from what the test changes.
struct Shaped {
    inner: Counter,
    layout: Layout,
    terms: Vec<String>,
    physics: Option<PhysicsSettings>,
}

impl Environment for Shaped {
    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn reward_terms(&self) -> &[String] {
        &self.terms
    }
    fn physics(&self) -> Option<&PhysicsSettings> {
        self.physics.as_ref()
    }
    fn reset(&mut self, seed: u64, observation: &mut [f32]) -> Result<(), EnvError> {
        self.inner.reset(seed, observation)
    }
    fn step(&mut self, a: &[f32], o: &mut [f32], r: &mut [f32]) -> Result<Outcome, EnvError> {
        self.inner.step(a, o, r)
    }
}

fn settings(steps: u32) -> PhysicsSettings {
    PhysicsSettings {
        rapier_version: "0.36.1".to_owned(),
        features: Vec::new(),
        steps_per_second: steps,
        gravity: [0.0, -9.81, 0.0],
        joints: JointKind::Impulse,
        solver_iterations: 8,
        internal_pgs_iterations: 1,
        stabilization_iterations: 1,
        warmstart_joints: true,
        max_ccd_substeps: 1,
    }
}

/// A factory whose environment `odd` is changed by `change`; the others are plain.
fn shaped(odd: usize, change: fn(&mut Shaped)) -> Factory {
    Box::new(move |index| {
        let mut env = Shaped {
            inner: Counter::new(index, run, Arc::default()),
            layout: crate::support::layout(),
            terms: vec!["alive".to_owned(), "effort".to_owned()],
            physics: Some(settings(60)),
        };
        if index == odd {
            change(&mut env);
        }
        Ok(Box::new(env))
    })
}

/// The error of a batch that is refused; a batch that is not refused gives an error no test wants.
fn refused(factory: Factory, n: usize, threads: usize) -> BatchError {
    match Batch::new(factory, n, threads) {
        Err(error) => error,
        Ok(_) => BatchError::NotReset,
    }
}

fn plain() -> Factory {
    probed(run, &Arc::default())
}

// AC: MP-05.2
#[test]
fn a_batch_refuses_sizes_it_cannot_run() {
    assert!(matches!(refused(plain(), 0, 1), BatchError::NoEnvironments));
    assert!(matches!(refused(plain(), 1, 0), BatchError::NoThreads));
    // The element count of the arrays overflows, their bytes overflow, and the slots cannot be
    // allocated: the first two without, the last with a count that does not overflow anything.
    for n in [usize::MAX / 2, 1 << 61, 1_000_000_000_000_000] {
        assert!(
            matches!(refused(plain(), n, 1), BatchError::TooLarge),
            "{n}"
        );
    }
}

// AC: MP-05.2
#[test]
fn a_batch_refuses_an_invalid_shape() {
    let bad = |change| refused(shaped(0, change), 2, 1);
    assert!(matches!(
        bad(|e| e.layout.name = "Bad Name".into()),
        BatchError::Layout(_)
    ));
    assert!(matches!(
        bad(|e| e.physics = Some(settings(0))),
        BatchError::Physics(_)
    ));
    assert!(matches!(
        bad(|e| e.terms.clear()),
        BatchError::NoRewardTerms
    ));
    assert!(matches!(
        bad(|e| e.terms[1] = String::new()),
        BatchError::RewardTermName { index: 1 }
    ));
    assert!(matches!(
        bad(|e| e.terms[1] = "alive".into()),
        BatchError::RewardTermName { index: 1 }
    ));
}

// AC: MP-05.2
#[test]
fn a_batch_refuses_environments_that_differ() {
    let differs = |change| refused(shaped(1, change), 3, 2);
    let mismatch = |error| match error {
        BatchError::Mismatch { env: 1, what } => what,
        _ => "not a mismatch of environment 1",
    };
    assert_eq!(mismatch(differs(|e| e.layout.layout_version = 2)), "layout");
    assert_eq!(mismatch(differs(|e| e.terms.swap(0, 1))), "reward terms");
    assert_eq!(
        mismatch(differs(|e| e.physics = Some(settings(30)))),
        "physics settings"
    );
    assert_eq!(mismatch(differs(|e| e.physics = None)), "physics settings");
}

// AC: MP-05.2
#[test]
fn a_batch_refuses_a_factory_that_fails_or_panics() {
    let failing: Factory = Box::new(|index| {
        if index == 2 {
            Err(EnvError::new("no"))
        } else {
            Ok(Box::new(Counter::new(index, run, Arc::default())))
        }
    });
    assert!(matches!(
        refused(failing, 3, 1),
        BatchError::Build {
            env: 2,
            cause: Cause::Error(_)
        }
    ));
    let panicking: Factory =
        Box::new(|_| std::panic::resume_unwind(Box::new(String::from("boom"))));
    assert!(matches!(
        refused(panicking, 1, 1),
        BatchError::Build { env: 0, cause: Cause::Panic(text) } if text == "boom"
    ));
}

// AC: MP-05.2
#[test]
fn a_wrong_size_leaves_the_batch_usable() {
    let probe = Arc::new(Probe::default());
    let mut rig = Rig::new(Batch::new(probed(run, &probe), 2, 2).unwrap());
    rig.reset(Some(1)).unwrap();
    let error = rig.step(&[0.0; 3]).unwrap_err();
    assert!(matches!(
        error,
        BatchError::Size {
            what: "actions",
            expected: 2,
            found: 3
        }
    ));
    assert_eq!(probe.steps(), 0);
    assert!(rig.batch.reset(Some(1), &mut [0.0; 5]).is_err());
    assert!(!rig.step(&[0.0; 2]).unwrap());
    assert_eq!(rig.row(0)[1], 1.0);
    assert_eq!(probe.builds(), 2);
}

// AC: MP-05.2
#[test]
fn every_buffer_of_a_step_and_a_reset_is_checked() {
    type Spoil = fn(&mut Rig);
    let cases: [(&str, Spoil); 6] = [
        ("observations", |r| {
            r.observations.pop();
        }),
        ("reward terms", |r| r.reward_terms.push(0.0)),
        ("rewards", |r| r.rewards.push(0.0)),
        ("terminated", |r| {
            r.terminated.pop();
        }),
        ("truncated", |r| r.truncated.push(false)),
        ("final observations", |r| r.finals.push(0.0)),
    ];
    for (name, spoil) in cases {
        let probe = Arc::new(Probe::default());
        let mut rig = Rig::new(Batch::new(probed(run, &probe), 2, 2).unwrap());
        rig.reset(Some(1)).unwrap();
        spoil(&mut rig);
        match rig.step(&[0.0; 2]) {
            Err(BatchError::Size { what, .. }) => assert_eq!(what, name),
            _ => assert_eq!(name, "a size error"),
        }
        assert_eq!(probe.steps(), 0, "{name}");
    }
    let mut rig = rig(run, 2, 2).unwrap();
    assert!(matches!(
        rig.batch.reset(Some(1), &mut [0.0; 7]),
        Err(BatchError::Size {
            what: "observations",
            expected: 6,
            found: 7
        })
    ));
    assert_eq!(rig.batch.base_seed(), None);
}
