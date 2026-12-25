//! What every environment of a batch shares, and the checks against it.

use std::collections::HashSet;

use motion_formats::layout::{self, Layout};
use motion_formats::physics::PhysicsSettings;

use crate::Environment;
use crate::error::{BatchError, Cause};

/// Layout, reward terms, physics settings and the sizes that follow from them.
#[derive(Debug, Clone)]
pub(crate) struct Shape {
    pub(crate) layout: Layout,
    pub(crate) reward_terms: Vec<String>,
    pub(crate) physics: Option<PhysicsSettings>,
    pub(crate) observation_size: usize,
    pub(crate) action_size: usize,
}

impl Shape {
    /// The shape of `env`, after checking that it is valid.
    pub(crate) fn of(env: &dyn Environment) -> Result<Self, BatchError> {
        let layout = env.layout().clone();
        layout::validate(&layout).map_err(BatchError::Layout)?;
        let physics = env.physics().cloned();
        if let Some(settings) = &physics {
            settings.validate().map_err(BatchError::Physics)?;
        }
        let reward_terms = env.reward_terms().to_vec();
        if reward_terms.is_empty() {
            return Err(BatchError::NoRewardTerms);
        }
        let mut seen = HashSet::new();
        for (index, name) in reward_terms.iter().enumerate() {
            if name.is_empty() || !seen.insert(name.as_str()) {
                return Err(BatchError::RewardTermName { index });
            }
        }
        Ok(Self {
            observation_size: layout.observation_size(),
            action_size: layout.action_size(),
            layout,
            reward_terms,
            physics,
        })
    }

    /// Checks that environment `index` has this shape.
    pub(crate) fn check(&self, index: usize, env: &dyn Environment) -> Result<(), BatchError> {
        let mismatch = |what| Err(BatchError::Mismatch { env: index, what });
        if env.layout() != &self.layout {
            return mismatch("layout");
        }
        if env.reward_terms() != self.reward_terms.as_slice() {
            return mismatch("reward terms");
        }
        if env.physics() != self.physics.as_ref() {
            return mismatch("physics settings");
        }
        Ok(())
    }

    /// The first number of `observation` that is not finite, as a cause.
    pub(crate) fn check_observation(&self, observation: &[f32]) -> Result<(), Cause> {
        match observation.iter().position(|x| !x.is_finite()) {
            None => Ok(()),
            Some(at) => {
                let (term, component) = name_at(
                    self.layout
                        .observations
                        .iter()
                        .map(|t| (t.name.as_str(), t.components.as_slice())),
                    at,
                );
                Err(Cause::Observation { term, component })
            }
        }
    }

    /// The first reward term that is not finite, as a cause.
    pub(crate) fn check_rewards(&self, rewards: &[f32]) -> Result<(), Cause> {
        match rewards.iter().position(|x| !x.is_finite()) {
            None => Ok(()),
            Some(at) => Err(Cause::Reward {
                term: self.reward_terms.get(at).cloned().unwrap_or_default(),
            }),
        }
    }

    /// The term and component of the action number at `at`, for a message.
    pub(crate) fn action_name(&self, at: usize) -> (String, String) {
        name_at(
            self.layout
                .actions
                .iter()
                .map(|t| (t.name.as_str(), t.components.as_slice())),
            at,
        )
    }
}

/// The term and component that hold flat position `at`.
fn name_at<'a>(
    terms: impl Iterator<Item = (&'a str, &'a [String])>,
    at: usize,
) -> (String, String) {
    let mut start = 0;
    for (name, components) in terms {
        if at < start + components.len() {
            let component = components.get(at - start).cloned().unwrap_or_default();
            return (name.to_owned(), component);
        }
        start += components.len();
    }
    (String::new(), String::new())
}
