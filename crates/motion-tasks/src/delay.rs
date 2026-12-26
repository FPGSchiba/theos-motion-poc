//! The control delay: targets reach the motors a whole number of steps after they were chosen.

use std::collections::VecDeque;

/// A queue that holds the targets of the last `steps` steps and hands them back that many steps later.
#[derive(Clone, Debug)]
pub struct Delay {
    axes: usize,
    queue: VecDeque<f32>,
    due: Vec<f32>,
}

impl Delay {
    /// A queue of `steps` rest targets (all zeros) for `axes` axes.
    #[must_use]
    pub fn new(steps: u32, axes: usize) -> Self {
        let held = usize::try_from(steps)
            .unwrap_or(usize::MAX)
            .saturating_mul(axes);
        Self {
            axes,
            queue: VecDeque::from(vec![0.0; held]),
            due: vec![0.0; axes],
        }
    }

    /// Pushes this step's targets and returns the ones that are due now. The slice must have one
    /// target per axis (the environment checks the action length first); a shorter one is padded
    /// with zeros and a longer one cut, so a wrong length never panics.
    pub fn push(&mut self, targets: &[f32]) -> &[f32] {
        let padded = targets
            .iter()
            .copied()
            .chain(std::iter::repeat(0.0))
            .take(self.axes);
        self.queue.extend(padded);
        for slot in &mut self.due {
            *slot = self.queue.pop_front().unwrap_or(0.0);
        }
        &self.due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC: MP-09.1
    #[test]
    fn a_wrong_length_is_padded_or_cut_without_panic() {
        let mut delay = Delay::new(0, 2);
        assert_eq!(delay.push(&[1.0]), &[1.0, 0.0]);
        assert_eq!(delay.push(&[1.0, 2.0, 3.0]), &[1.0, 2.0]);
        assert_eq!(delay.push(&[]), &[0.0, 0.0]);
    }
}
