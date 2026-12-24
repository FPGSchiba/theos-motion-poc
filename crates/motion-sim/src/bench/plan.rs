//! What the bench measures: how many dolls, and how many steps of each.

use crate::SimError;

/// The numbers of dolls to time, each once, and the steps timed for each. Always valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub(super) dolls: Vec<u32>,
    pub(super) steps: u32,
}

impl Plan {
    /// The counts of dolls are timed in the order given.
    ///
    /// # Errors
    /// [`SimError::BenchPlan`] for no counts, a count of 0, a count twice, or 0 steps.
    pub fn new(dolls: &[u32], steps: u32) -> Result<Self, SimError> {
        let refuse = |reason| Err(SimError::BenchPlan { reason });
        if dolls.is_empty() {
            return refuse("there is no number of dolls to time");
        }
        if dolls.contains(&0) {
            return refuse("a number of dolls is 0");
        }
        let mut sorted = dolls.to_vec();
        sorted.sort_unstable();
        if sorted.windows(2).any(|pair| pair[0] == pair[1]) {
            return refuse("a number of dolls is given twice");
        }
        if steps == 0 {
            return refuse("there are 0 steps to time");
        }
        Ok(Self {
            dolls: dolls.to_vec(),
            steps,
        })
    }
}
