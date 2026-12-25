//! The best setting of a grid (§5.6): the one that stays up and keeps pace with the least help.

use motion_formats::results::Measure;

/// The pelvis may drift this far from the clip's, in cm, over the scenes of a setting.
pub(crate) const PACE_LIMIT_CM: f64 = 50.0;

/// The best setting of a grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Best {
    /// Its place in the grid.
    pub index: usize,
    /// How many settings stay up and keep pace.
    pub usable: usize,
}

/// The value called `name`; one that is NaN counts as absent, since nothing compares with it.
pub(super) fn value(point: &[Measure], name: &str) -> Option<f64> {
    let found = point.iter().find(|m| m.name == name);
    found.map(|m| m.value).filter(|value| !value.is_nan())
}

/// The `helper_share` of a point that stays up (no fall, no broken episode) and keeps pace
/// (`pelvis_drift` below [`PACE_LIMIT_CM`]); a point without one of these values is not usable.
fn usable_share(point: &[Measure]) -> Option<f64> {
    let stays_up =
        value(point, "falls") == Some(0.0) && value(point, "broken_episodes") == Some(0.0);
    let keeps_pace = value(point, "pelvis_drift").is_some_and(|d| d < PACE_LIMIT_CM);
    if stays_up && keeps_pace {
        value(point, "helper_share")
    } else {
        None
    }
}

/// The best of `points`, which hold the values of every setting in the order of the grid.
///
/// The usable setting with the lowest `helper_share` wins and the first wins a tie. With none
/// usable the one with the longest `measured_time` wins, and `usable` is 0. No points give `None`.
pub(crate) fn best(points: &[Vec<Measure>]) -> Option<Best> {
    let mut usable = 0;
    let mut lowest: Option<(usize, f64)> = None;
    for (index, point) in points.iter().enumerate() {
        if let Some(share) = usable_share(point) {
            usable += 1;
            if lowest.is_none_or(|(_, least)| share < least) {
                lowest = Some((index, share));
            }
        }
    }
    if let Some((index, _)) = lowest {
        return Some(Best { index, usable });
    }
    let mut longest: Option<(usize, f64)> = None;
    for (index, point) in points.iter().enumerate() {
        let time = value(point, "measured_time").unwrap_or(f64::NEG_INFINITY);
        if longest.is_none_or(|(_, most)| time > most) {
            longest = Some((index, time));
        }
    }
    longest.map(|(index, _)| Best { index, usable: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(name: &str, value: f64) -> Measure {
        Measure {
            name: name.to_owned(),
            value,
            unit: String::new(),
            conditions: None,
        }
    }

    /// A made-up point; `drift` is left out when `None`.
    fn point(falls: f64, broken: f64, drift: Option<f64>, share: f64, time: f64) -> Vec<Measure> {
        let mut m = vec![
            measure("falls", falls),
            measure("broken_episodes", broken),
            measure("helper_share", share),
            measure("measured_time", time),
        ];
        m.extend(drift.map(|d| measure("pelvis_drift", d)));
        m
    }

    fn good(share: f64) -> Vec<Measure> {
        point(0.0, 0.0, Some(10.0), share, 150.0)
    }

    // AC: MP-08.4
    #[test]
    fn the_lowest_helper_share_of_the_usable_wins() {
        let points = [good(30.0), good(12.0), good(20.0)];
        assert_eq!(
            best(&points),
            Some(Best {
                index: 1,
                usable: 3
            })
        );
    }

    // AC: MP-08.4
    #[test]
    fn a_fall_a_broken_episode_or_a_drift_of_50_is_not_usable() {
        let points = [
            point(1.0, 0.0, Some(10.0), 1.0, 150.0),
            point(0.0, 1.0, Some(10.0), 2.0, 150.0),
            point(0.0, 0.0, Some(50.0), 3.0, 150.0),
            point(0.0, 0.0, Some(49.9), 40.0, 150.0),
            good(41.0),
        ];
        assert_eq!(
            best(&points),
            Some(Best {
                index: 3,
                usable: 2
            })
        );
    }

    // AC: MP-08.4
    #[test]
    fn the_first_wins_a_tie() {
        let points = [good(30.0), good(20.0), good(20.0)];
        assert_eq!(best(&points).map(|b| b.index), Some(1));
    }

    // AC: MP-08.4
    #[test]
    fn a_point_without_pelvis_drift_is_not_usable() {
        let points = [point(0.0, 0.0, None, 1.0, 150.0), good(9.0)];
        assert_eq!(
            best(&points),
            Some(Best {
                index: 1,
                usable: 1
            })
        );
    }

    // AC: MP-08.4
    #[test]
    fn with_none_usable_the_longest_measured_time_wins() {
        let points = [
            point(1.0, 0.0, Some(10.0), 1.0, 20.0),
            point(1.0, 0.0, Some(10.0), 9.0, 90.0),
            point(0.0, 0.0, None, 5.0, 60.0),
        ];
        assert_eq!(
            best(&points),
            Some(Best {
                index: 1,
                usable: 0
            })
        );
    }

    // AC: MP-08.4
    #[test]
    fn the_first_longest_wins_when_none_is_usable() {
        let points = [
            point(1.0, 0.0, Some(10.0), 1.0, 90.0),
            point(1.0, 0.0, Some(10.0), 1.0, 90.0),
        ];
        assert_eq!(best(&points).map(|b| b.index), Some(0));
    }

    // AC: MP-08.4
    #[test]
    fn no_points_give_none() {
        assert_eq!(best(&[]), None);
    }

    #[test]
    fn a_value_that_is_nan_counts_as_absent() {
        // First in the list, a NaN would never be beaten.
        let points = [good(f64::NAN), good(20.0), good(12.0)];
        assert_eq!(
            best(&points),
            Some(Best {
                index: 2,
                usable: 2
            })
        );
        let fallen = |time| point(1.0, 0.0, Some(10.0), 1.0, time);
        let points = [fallen(f64::NAN), fallen(20.0), fallen(90.0)];
        assert_eq!(best(&points).map(|b| b.index), Some(2));
    }
}
