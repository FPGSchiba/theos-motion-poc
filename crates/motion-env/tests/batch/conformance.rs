//! The conformance check (MP-05.4): a good environment passes, and each broken promise of the
//! trait is reported under its own variant. The environments here are synthetic.

use std::cell::Cell;
use std::panic::resume_unwind;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use motion_env::conformance::{Violation, check};
use motion_env::{BatchError, Cause, EnvError, Environment, Factory, Outcome};
use motion_formats::layout::Layout;
use motion_formats::physics::{JointKind, PhysicsSettings};

use super::support::layout;

thread_local! {
    static RESETS_ON_THREAD: Cell<u64> = const { Cell::new(0) };
    static SEED_ON_THREAD: Cell<u64> = const { Cell::new(0) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    CountsResets,
    ReadsThreadLocal,
    ReadsGlobalAtBuild,
    ReadsThreadLocalInStep,
    OutcomeReadsObservation,
    ChangesLayout,
    ChangesTerms,
    ChangesPhysics,
    SkipsObservation,
    SkipsReward,
    PanicsInStepThree,
    OtherTermsInEnvOne,
}

/// Observation `[seed + extra, step, action]`, rewards `[1, -action]`; `fault` breaks one promise.
struct Faulty {
    fault: Fault,
    layout: Layout,
    terms: Vec<String>,
    physics: Option<PhysicsSettings>,
    built_with: u64,
    resets: u64,
    step: u64,
    seed: u64,
}

impl Faulty {
    fn extra(&self) -> u64 {
        match self.fault {
            Fault::CountsResets => self.resets,
            Fault::ReadsThreadLocal => RESETS_ON_THREAD.with(Cell::get),
            Fault::ReadsGlobalAtBuild => self.built_with,
            Fault::ReadsThreadLocalInStep if self.step > 0 => SEED_ON_THREAD.with(Cell::get),
            _ => 0,
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "small numbers are exact")]
    fn write(&self, observation: &mut [f32], action: f32) {
        observation[0] = ((self.seed & 0xffff) + self.extra()) as f32;
        if self.fault != Fault::SkipsObservation {
            observation[1] = self.step as f32;
        }
        observation[2] = action;
    }
}

impl Environment for Faulty {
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
        self.resets += 1;
        RESETS_ON_THREAD.with(|count| count.set(count.get() + 1));
        self.step = 0;
        self.seed = seed;
        SEED_ON_THREAD.with(|stored| stored.set(seed & 0xffff));
        self.write(observation, 0.0);
        Ok(())
    }

    fn step(
        &mut self,
        action: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError> {
        self.step += 1;
        if self.fault == Fault::PanicsInStepThree && self.step == 3 {
            resume_unwind(Box::new("scripted panic"));
        }
        if self.fault == Fault::ChangesLayout {
            "changed".clone_into(&mut self.layout.name);
        }
        let reads_old_observation = observation[0].is_nan();
        if self.fault == Fault::ChangesTerms {
            "changed".clone_into(&mut self.terms[1]);
        }
        if self.fault == Fault::ChangesPhysics {
            self.physics = Some(settings(120));
        }
        self.write(observation, action[0]);
        rewards[0] = 1.0;
        if self.fault != Fault::SkipsReward {
            rewards[1] = -action[0];
        }
        if self.fault == Fault::OutcomeReadsObservation && reads_old_observation {
            return Ok(Outcome::Terminated);
        }
        Ok(Outcome::Running)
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

fn factory(fault: Fault) -> Factory {
    let builds = Arc::new(AtomicU64::new(0));
    Box::new(move |index| {
        let second = if fault == Fault::OtherTermsInEnvOne && index == 1 {
            "other"
        } else {
            "effort"
        };
        Ok(Box::new(Faulty {
            fault,
            layout: layout(),
            terms: vec!["alive".to_owned(), second.to_owned()],
            physics: (fault == Fault::ChangesPhysics).then(|| settings(60)),
            built_with: builds.fetch_add(1, Ordering::SeqCst),
            resets: 0,
            step: 0,
            seed: 0,
        }))
    })
}

// AC: MP-05.4
#[test]
fn a_good_environment_passes() {
    let result = check(&factory(Fault::None));
    assert!(result.is_ok(), "{result:?}");
}

// AC: MP-05.4
#[test]
fn a_counter_over_resets_is_not_repeated_after_another_episode() {
    let result = check(&factory(Fault::CountsResets));
    assert!(
        matches!(
            result,
            Err(Violation::NotRepeated {
                how: "after another episode",
                ..
            })
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn a_thread_local_is_not_repeated_on_another_thread() {
    let result = check(&factory(Fault::ReadsThreadLocal));
    assert!(
        matches!(
            result,
            Err(Violation::NotRepeated {
                how: "on another thread",
                ..
            })
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn a_global_counter_in_the_factory_is_not_repeated_in_a_fresh_environment() {
    let result = check(&factory(Fault::ReadsGlobalAtBuild));
    assert!(
        matches!(
            result,
            Err(Violation::NotRepeated {
                how: "in a fresh environment",
                ..
            })
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn a_layout_that_changes_after_a_step_is_reported() {
    let result = check(&factory(Fault::ChangesLayout));
    assert!(
        matches!(result, Err(Violation::Changed { what: "layout" })),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn a_skipped_observation_element_is_not_written() {
    let result = check(&factory(Fault::SkipsObservation));
    assert!(
        matches!(
            result,
            Err(Violation::NotWritten {
                what: "observation"
            })
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn a_skipped_reward_is_not_written() {
    let result = check(&factory(Fault::SkipsReward));
    assert!(
        matches!(result, Err(Violation::NotWritten { what: "rewards" })),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn a_panic_in_step_three_fails_at_step_three() {
    let result = check(&factory(Fault::PanicsInStepThree));
    assert!(
        matches!(
            result,
            Err(Violation::Failed {
                step: 3,
                cause: Cause::Panic(_)
            })
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn environments_with_different_terms_are_refused_as_a_batch_would() {
    let result = check(&factory(Fault::OtherTermsInEnvOne));
    assert!(
        matches!(
            result,
            Err(Violation::Shape(BatchError::Mismatch {
                env: 1,
                what: "reward terms"
            }))
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn a_violation_says_what_was_promised() {
    let text =
        check(&factory(Fault::SkipsReward)).map_or_else(|v| v.to_string(), |()| String::new());
    assert!(
        text.contains("rewards") && text.contains("every element"),
        "{text}"
    );
}

// AC: MP-05.4
#[test]
fn a_thread_local_written_in_reset_and_read_in_step_is_not_repeated_on_another_thread() {
    let result = check(&factory(Fault::ReadsThreadLocalInStep));
    assert!(
        matches!(
            result,
            Err(Violation::NotRepeated {
                how: "on another thread",
                ..
            })
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn an_outcome_that_follows_the_old_observation_is_not_written() {
    let result = check(&factory(Fault::OutcomeReadsObservation));
    assert!(
        matches!(
            result,
            Err(Violation::NotWritten {
                what: "observation"
            })
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn reward_terms_that_change_after_a_step_are_reported() {
    let result = check(&factory(Fault::ChangesTerms));
    assert!(
        matches!(
            result,
            Err(Violation::Changed {
                what: "reward terms"
            })
        ),
        "{result:?}"
    );
}

// AC: MP-05.4
#[test]
fn physics_settings_that_change_after_a_step_are_reported() {
    let result = check(&factory(Fault::ChangesPhysics));
    assert!(
        matches!(
            result,
            Err(Violation::Changed {
                what: "physics settings"
            })
        ),
        "{result:?}"
    );
}
