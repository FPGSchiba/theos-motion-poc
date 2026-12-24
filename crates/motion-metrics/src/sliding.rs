//! Foot sliding: how far the planted foot moves over the ground, per footstep (spec §5.5).

use motion_formats::body::Role;
use motion_formats::episode::{Contact, ContactOther, PartState, Step};

use crate::error::MetricsError;
use crate::geometry::{carried, local_of, vec3};
use crate::measured::Measured;
use crate::number::as_f64;
use crate::totals::{Input, Metric, Value};

/// Touching steps this far apart (the steps between them plus one) belong to one footstep.
const BRIDGED: usize = 3;
/// A footstep has at least this many touching steps.
const LEAST_TOUCHING: usize = 3;
/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// How many footsteps there were, and how far their feet slid in all.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sliding {
    footsteps: u64,
    metres: f64,
}

impl Metric for Sliding {
    fn of(_input: &Input<'_>, measured: &Measured<'_>) -> Result<Self, MetricsError> {
        let steps = measured.steps();
        let feet = measured
            .header()
            .body
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.roles.as_ref().is_some_and(|r| r.contains(&Role::Foot)))
            .map(|(place, _)| u32::try_from(place).unwrap_or(u32::MAX));
        Ok(feet
            .map(|foot| of_foot(steps, foot))
            .fold(Self::default(), Metric::add))
    }

    fn add(self, other: Self) -> Self {
        Self {
            footsteps: self.footsteps + other.footsteps,
            metres: self.metres + other.metres,
        }
    }

    fn values(&self) -> Vec<Value> {
        let mut values = vec![Value::new("footsteps", as_f64(self.footsteps), "count")];
        if self.footsteps > 0 {
            let per_footstep = self.metres * MM / as_f64(self.footsteps);
            values.push(Value::new("foot_sliding", per_footstep, "mm per footstep"));
        }
        values
    }
}

/// The footsteps of the part `foot` in `steps`, and their slides.
fn of_foot(steps: &[Step], foot: u32) -> Sliding {
    let touching: Vec<bool> = steps
        .iter()
        .map(|step| !ground_contacts(step, foot).is_empty())
        .collect();
    let places: Vec<usize> = (0..steps.len()).filter(|&n| touching[n]).collect();
    runs(&places)
        .iter()
        .filter(|run| run.len() >= LEAST_TOUCHING)
        .fold(Sliding::default(), |sum, run| {
            let metres = run
                .iter()
                .filter(|&&n| n > 0 && touching[n - 1])
                .map(|&n| slide(&steps[n - 1], &steps[n], foot))
                .sum::<f64>();
            Sliding {
                footsteps: sum.footsteps + 1,
                metres: sum.metres + metres,
            }
        })
}

/// The touching steps `places` (in order) cut into runs, bridging small gaps.
fn runs(places: &[usize]) -> Vec<Vec<usize>> {
    places.iter().fold(Vec::new(), |mut runs, &n| {
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|&last| n - last <= BRIDGED) => run.push(n),
            _ => runs.push(vec![n]),
        }
        runs
    })
}

/// The contacts of the part `foot` with the ground in `step`.
fn ground_contacts(step: &Step, foot: u32) -> Vec<&Contact> {
    step.contacts
        .iter()
        .filter(|contact| contact.part == foot && contact.other == ContactOther::Ground)
        .collect()
}

/// The slide in metres of the part `foot` in `now`, which touches in `before` and `now`: the
/// slides of its contacts, weighted by their impulses.
fn slide(before: &Step, now: &Step, foot: u32) -> f64 {
    let (Some(then), Some(at)) = (
        before.parts.get(usize_of(foot)),
        now.parts.get(usize_of(foot)),
    ) else {
        return 0.0;
    };
    let contacts = ground_contacts(now, foot);
    let impulses: Vec<f64> = contacts.iter().map(|c| f64::from(c.impulse)).collect();
    let weights = if impulses.iter().sum::<f64>() > 0.0 {
        impulses
    } else {
        vec![1.0; contacts.len()]
    };
    let total: f64 = weights.iter().sum();
    contacts
        .iter()
        .zip(&weights)
        .map(|(contact, w)| w * contact_slide(then, at, contact))
        .sum::<f64>()
        / total
}

/// How far the point of the foot that is at `contact.point` in `at` moved over the ground since
/// `then`: its displacement without the part along the normal.
fn contact_slide(then: &PartState, at: &PartState, contact: &Contact) -> f64 {
    let point = vec3(&contact.point);
    let before = carried(then, local_of(at, point));
    let moved = point - before;
    let normal = vec3(&contact.normal).normalize_or_zero();
    (moved - normal * moved.dot(normal)).length()
}

fn usize_of(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}
