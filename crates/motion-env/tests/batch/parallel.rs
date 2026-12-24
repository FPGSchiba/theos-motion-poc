//! The batch steps its environments at the same time (MP-05.3).

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use crate::support::{Probe, Rig, probed, run, seed_number};
use motion_env::{Batch, EnvError, Environment, Factory, Outcome};
use motion_formats::layout::Layout;
use motion_formats::physics::PhysicsSettings;

const WAIT: Duration = Duration::from_secs(30);

/// Synthetic: in every step it sends to its partner and waits for the partner's message, so a
/// step ends only when both environments run at the same time.
struct Partner {
    layout: Layout,
    terms: Vec<String>,
    send: Sender<()>,
    receive: Receiver<()>,
}

impl Environment for Partner {
    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn reward_terms(&self) -> &[String] {
        &self.terms
    }
    fn physics(&self) -> Option<&PhysicsSettings> {
        None
    }
    fn reset(&mut self, _: u64, observation: &mut [f32]) -> Result<(), EnvError> {
        observation.fill(0.0);
        Ok(())
    }
    fn step(
        &mut self,
        _: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError> {
        self.send
            .send(())
            .map_err(|e| EnvError::new(e.to_string()))?;
        self.receive
            .recv_timeout(WAIT)
            .map_err(|e| EnvError::new(format!("the partner did not step: {e}")))?;
        observation.fill(0.0);
        rewards.fill(0.0);
        Ok(Outcome::Running)
    }
}

fn partners() -> Factory {
    let (a_to_b, b_from_a) = channel();
    let (b_to_a, a_from_b) = channel();
    let ends = Mutex::new(vec![
        Some(Partner {
            layout: crate::support::layout(),
            terms: terms(),
            send: b_to_a,
            receive: b_from_a,
        }),
        Some(Partner {
            layout: crate::support::layout(),
            terms: terms(),
            send: a_to_b,
            receive: a_from_b,
        }),
    ]);
    Box::new(move |index| {
        let mut ends = ends.lock().map_err(|_| EnvError::new("lock poisoned"))?;
        let end = ends.get_mut(index).and_then(Option::take);
        end.map(|e| Box::new(e) as Box<dyn Environment>)
            .ok_or_else(|| EnvError::new("built twice"))
    })
}

fn terms() -> Vec<String> {
    vec!["alive".to_owned(), "effort".to_owned()]
}

// AC: MP-05.3
#[test]
fn two_environments_step_at_the_same_time() {
    let mut rig = Rig::new(Batch::new(partners(), 2, 2).unwrap());
    rig.reset(Some(1)).unwrap();
    assert!(!rig.step(&[0.0; 2]).unwrap());
}

// AC: MP-05.3
#[test]
fn more_threads_than_environments() {
    let probe = Arc::new(Probe::default());
    let mut rig = Rig::new(Batch::new(probed(run, &probe), 1, 8).unwrap());
    assert_eq!(rig.batch.threads(), 8);
    rig.reset(Some(1)).unwrap();
    assert_eq!(rig.row(0)[0], seed_number(1, 0, 0));
    assert!(!rig.step(&[0.5]).unwrap());
    assert_eq!(rig.row(0)[1..], [1.0, 0.5]);
    assert_eq!(rig.final_row(0), [0.0; 3]);
    assert_eq!((probe.builds(), probe.steps()), (1, 1));
}

/// The threads that ran `reset` and `step` of the environments of one factory.
#[derive(Default)]
struct Threads {
    reset: Mutex<HashSet<ThreadId>>,
    step: Mutex<HashSet<ThreadId>>,
}

impl Threads {
    fn note(set: &Mutex<HashSet<ThreadId>>) -> Result<(), EnvError> {
        set.lock()
            .map_err(|_| EnvError::new("lock poisoned"))?
            .insert(thread::current().id());
        // A little work, so that every thread of the pool gets to take some environments.
        thread::sleep(Duration::from_micros(200));
        Ok(())
    }

    fn ids(set: &Mutex<HashSet<ThreadId>>) -> HashSet<ThreadId> {
        set.lock().map(|ids| ids.clone()).unwrap_or_default()
    }
}

/// Synthetic: notes the thread it runs on in `reset` and in `step`.
struct Noting {
    layout: Layout,
    terms: Vec<String>,
    threads: Arc<Threads>,
}

impl Environment for Noting {
    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn reward_terms(&self) -> &[String] {
        &self.terms
    }
    fn physics(&self) -> Option<&PhysicsSettings> {
        None
    }
    fn reset(&mut self, _: u64, observation: &mut [f32]) -> Result<(), EnvError> {
        Threads::note(&self.threads.reset)?;
        observation.fill(0.0);
        Ok(())
    }
    fn step(
        &mut self,
        _: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError> {
        Threads::note(&self.threads.step)?;
        observation.fill(0.0);
        rewards.fill(0.0);
        Ok(Outcome::Running)
    }
}

fn noting(threads: &Arc<Threads>) -> Factory {
    let threads = Arc::clone(threads);
    Box::new(move |_| {
        Ok(Box::new(Noting {
            layout: crate::support::layout(),
            terms: terms(),
            threads: Arc::clone(&threads),
        }))
    })
}

// AC: MP-05.3
#[test]
fn the_pool_of_the_batch_does_all_the_work() {
    const ENVS: usize = 64;
    let caller = thread::current().id();
    for pool in [1, 2] {
        let seen = Arc::new(Threads::default());
        let mut rig = Rig::new(Batch::new(noting(&seen), ENVS, pool).unwrap());
        rig.reset(Some(1)).unwrap();
        for _ in 0..20 {
            rig.step(&[0.0; ENVS]).unwrap();
        }
        for (what, set) in [("reset", &seen.reset), ("step", &seen.step)] {
            let ids = Threads::ids(set);
            assert!(
                !ids.is_empty(),
                "{what}: no thread ran, with {pool} threads"
            );
            assert!(
                ids.len() <= pool,
                "{what}: {} threads for {pool}",
                ids.len()
            );
            assert!(
                !ids.contains(&caller),
                "{what}: the caller's thread did the work"
            );
        }
        if pool == 1 {
            assert_eq!(Threads::ids(&seen.step).len(), 1);
        }
    }
}

// AC: MP-05.3
#[test]
fn the_default_is_one_thread_per_logical_processor() {
    let expected = thread::available_parallelism().map_or(1, std::num::NonZero::get);
    assert_eq!(motion_env::default_threads(), expected);
}
