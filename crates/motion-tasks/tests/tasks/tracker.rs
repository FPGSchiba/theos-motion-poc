//! What the environment of the tasks that follow clips refuses of a task: a layout or reward terms that
//! do not begin with the shared ones. The task is a stand-in that is never played.

use std::sync::Arc;

use motion_drive::Driver;
use motion_formats::body::Body;
use motion_formats::episode::{PartState, Step};
use motion_formats::layout::Unit;
use motion_sim::settings::standard;
use motion_tasks::imitation::layout::layout;
use motion_tasks::layout_terms::{term, xyz};
use motion_tasks::tracking::reward::{TERMS, Weighted};
use motion_tasks::tracking::{Drawn, Rules, Shared, Tracker};
use motion_tasks::{TaskError, config};

use crate::imitation::settings;
use crate::synthetic::human;

/// A task that has only what its environments share.
struct StandIn(Shared);

impl Rules for StandIn {
    type Plan = ();
    type Goal = ();

    fn shared(&self) -> &Shared {
        &self.0
    }

    fn draw(&self, _seed: u64) -> Result<Drawn<()>, TaskError> {
        Err(config::refuse("", "the stand-in is not played".to_owned()))
    }

    fn goal(&self, (): (), _driver: &Driver, _body: &Body) -> Result<(), TaskError> {
        Ok(())
    }

    fn observe(&self, (): &(), _parts: &[PartState], _next: u32, _out: &mut [f32]) {}

    fn reward(&self, (): &(), _now: &Step, _out: &mut [f32]) {}
}

/// Makes the environment of a stand-in with a number and a reward term of its own, after `edit`.
fn made(edit: impl FnOnce(&mut Shared)) -> Result<(), Box<TaskError>> {
    let settings = settings(|_| ());
    let body = human();
    let mut layout = layout(&body);
    let own = term("own", Unit::Metre, xyz(), "The task's own.");
    layout.observations.push(own);
    let mut terms: Vec<String> = TERMS.iter().map(|term| term.name.to_owned()).collect();
    terms.push("own".to_owned());
    let mut shared = Shared {
        name: "stand-in",
        body,
        layout,
        terms,
        weights: Weighted::of(&settings.reward).expect("the weights"),
        physics: standard(),
        helper: settings.helper,
        lost: settings.lost,
    };
    edit(&mut shared);
    Tracker::new(Arc::new(StandIn(shared)))
        .map(drop)
        .map_err(Box::new)
}

/// The text a stand-in is refused with, after `edit`.
fn refused(edit: impl FnOnce(&mut Shared)) -> String {
    let error = made(edit).expect_err("must be refused");
    assert!(matches!(*error, TaskError::Rules { .. }), "{error:?}");
    let text = error.to_string();
    assert!(text.contains("the stand-in task"), "{text}");
    text
}

// AC: MP-12.1
#[test]
fn a_task_may_add_its_own_numbers_and_terms() {
    made(|_| ()).expect("an environment");
}

// AC: MP-12.1
#[test]
fn a_layout_without_the_shared_numbers_first_or_the_shared_action_is_refused() {
    let faults: [fn(&mut Shared); 5] = [
        |shared| shared.layout.observations.clear(),
        |shared| shared.layout.observations.rotate_right(1),
        |shared| shared.layout.observations.truncate(11),
        |shared| shared.layout.actions.clear(),
        |shared| shared.layout.actions[0].high[3] = 0.4,
    ];
    for fault in faults {
        let text = refused(fault);
        assert!(text.contains("layout"), "{text}");
    }
}

// AC: MP-12.1
#[test]
fn reward_terms_that_do_not_begin_with_the_shared_ones_are_refused() {
    let faults: [fn(&mut Shared); 3] = [
        |shared| shared.terms.truncate(13),
        |shared| shared.terms.swap(0, 1),
        |shared| shared.terms.rotate_right(1),
    ];
    for fault in faults {
        let text = refused(fault);
        assert!(text.contains("reward terms"), "{text}");
    }
}
