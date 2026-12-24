//! Which steps are strikes, given the speed of a tip in each step: `None` for a step that does not
//! count.

use motion_formats::strike::Detection;

/// The steps a search finds, in order: those of at least `min_speed` that no counting step within
/// `min_gap` beats. An earlier step beats one that is not faster, a later one only when it is
/// faster itself, so the earliest step wins a tie.
pub(super) fn peaks(speeds: &[Option<f64>], detection: &Detection) -> Vec<usize> {
    let least = f64::from(detection.min_speed);
    let gap = place(detection.min_gap);
    speeds
        .iter()
        .enumerate()
        .filter_map(|(n, speed)| Some((n, (*speed)?)))
        .filter(|&(n, speed)| {
            let before = &speeds[n.saturating_sub(gap)..n];
            let after = speeds.iter().skip(n + 1).take(gap);
            speed >= least
                && !before.iter().flatten().any(|&other| other >= speed)
                && !after.flatten().any(|&other| other > speed)
        })
        .map(|(n, _)| n)
        .collect()
}

/// The fastest counting step from `first` to `last`, both included; the earliest wins a tie.
pub(super) fn fastest(speeds: &[Option<f64>], first: u32, last: u32) -> Option<usize> {
    speeds
        .iter()
        .enumerate()
        .take(place(last).saturating_add(1))
        .skip(place(first))
        .filter_map(|(n, speed)| Some((n, (*speed)?)))
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
        .map(|(n, _)| n)
}

/// A step number or a number of steps of the format as a place in a list.
pub(super) fn place(steps: u32) -> usize {
    usize::try_from(steps).unwrap_or(usize::MAX)
}
