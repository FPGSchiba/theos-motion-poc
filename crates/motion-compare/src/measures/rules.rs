//! The limits as numbers: what a value says, and nothing about where it comes from.
//!
//! A value is compared as it is stored, never rounded.

use super::Verdict;

/// In %, of a setting that stays up.
pub(super) fn r1_helper_share(share: f64) -> Verdict {
    if share < 70.0 {
        Verdict::Good
    } else if share <= 90.0 {
        Verdict::InBetween
    } else {
        Verdict::Bad
    }
}

/// In %. Too little is as wrong as too much: punches that are all the same look like a machine's.
pub(super) fn r1_peak_spread(spread: f64) -> Verdict {
    if (3.0..=12.0).contains(&spread) {
        Verdict::Good
    } else if (1.0..=20.0).contains(&spread) {
        Verdict::InBetween
    } else {
        Verdict::Bad
    }
}

/// In % of the clip's peak.
pub(super) fn r1_peak_share(share: f64) -> Verdict {
    if share >= 80.0 {
        Verdict::Good
    } else if share >= 50.0 {
        Verdict::InBetween
    } else {
        Verdict::Bad
    }
}

/// Of 100 episodes.
pub(super) fn r2_survived(survived: f64) -> Verdict {
    pass_when(survived >= 95.0)
}

/// 1 in 10 minutes.
pub(super) fn r3_falls_per_minute(rate: f64) -> Verdict {
    at_most(rate, 0.1)
}

/// None is allowed.
pub(super) fn r3_falls_on_fixed_shoves(falls: f64) -> Verdict {
    at_most(falls, 0.0)
}

/// In cm.
pub(super) fn r3_joint_error(error: f64) -> Verdict {
    pass_when(error < 5.0)
}

/// In mm per footstep.
pub(super) fn r3_foot_sliding(sliding: f64) -> Verdict {
    pass_when(sliding < 20.0)
}

/// 1 when P10 is preferred. P08 and "no difference" are both 0, and neither is enough.
pub(super) fn r3_preference(prefers_p10: f64) -> Verdict {
    pass_when(prefers_p10 >= 1.0)
}

/// Of 100 strikes.
pub(super) fn r4_on_target(strikes: f64) -> Verdict {
    pass_when(strikes >= 99.0)
}

/// Of 100 strikes.
pub(super) fn r4_on_time(strikes: f64) -> Verdict {
    pass_when(strikes >= 90.0)
}

/// In %. Too little is as wrong as too much, as in R1.
pub(super) fn r4_peak_spread(spread: f64) -> Verdict {
    pass_when((3.0..=12.0).contains(&spread))
}

/// For a limit that comes from a file.
pub(super) fn at_most(value: f64, limit: f64) -> Verdict {
    pass_when(value <= limit)
}

fn pass_when(kept: bool) -> Verdict {
    if kept { Verdict::Pass } else { Verdict::Fail }
}

#[cfg(test)]
mod tests {
    use super::Verdict::{Bad, Fail, Good, InBetween, Pass};
    use super::*;

    fn assert_verdicts(rule: fn(f64) -> Verdict, expected: &[(f64, Verdict)]) {
        for &(value, verdict) in expected {
            assert_eq!(rule(value), verdict, "{value}");
        }
    }

    // AC: MP-11.1
    #[test]
    fn the_helper_share_of_r1_is_good_below_70_and_bad_above_90() {
        assert_verdicts(
            r1_helper_share,
            &[
                (69.999, Good),
                (70.0, InBetween),
                (90.0, InBetween),
                (90.001, Bad),
            ],
        );
    }

    // AC: MP-11.1
    #[test]
    fn the_spread_of_r1_is_good_from_3_to_12() {
        assert_verdicts(
            r1_peak_spread,
            &[
                (0.999, Bad),
                (1.0, InBetween),
                (2.999, InBetween),
                (3.0, Good),
                (12.0, Good),
                (12.001, InBetween),
                (20.0, InBetween),
                (20.001, Bad),
            ],
        );
    }

    // AC: MP-11.1
    #[test]
    fn the_peak_share_of_r1_is_good_from_80_and_bad_below_50() {
        assert_verdicts(
            r1_peak_share,
            &[
                (49.999, Bad),
                (50.0, InBetween),
                (79.999, InBetween),
                (80.0, Good),
            ],
        );
    }

    // AC: MP-11.1
    #[test]
    fn r2_passes_from_95() {
        assert_verdicts(r2_survived, &[(94.0, Fail), (95.0, Pass)]);
    }

    // AC: MP-11.1
    #[test]
    fn the_falls_of_r3_pass_up_to_their_limits() {
        assert_verdicts(
            r3_falls_per_minute,
            &[(0.0, Pass), (0.1, Pass), (0.1001, Fail)],
        );
        assert_verdicts(r3_falls_on_fixed_shoves, &[(0.0, Pass), (1.0, Fail)]);
    }

    // AC: MP-11.1
    #[test]
    fn the_errors_of_r3_pass_below_their_limits() {
        assert_verdicts(r3_joint_error, &[(4.999, Pass), (5.0, Fail)]);
        assert_verdicts(r3_foot_sliding, &[(19.999, Pass), (20.0, Fail)]);
    }

    // AC: MP-11.1
    #[test]
    fn only_a_preference_for_p10_passes() {
        assert_verdicts(r3_preference, &[(1.0, Pass), (0.0, Fail)]);
    }

    // AC: MP-12.2
    #[test]
    fn the_strikes_of_r4_pass_from_99_on_target_and_90_on_time() {
        assert_verdicts(r4_on_target, &[(98.0, Fail), (99.0, Pass), (100.0, Pass)]);
        assert_verdicts(r4_on_time, &[(89.0, Fail), (90.0, Pass), (100.0, Pass)]);
    }

    // AC: MP-12.2
    #[test]
    fn the_spread_of_r4_passes_from_3_to_12() {
        assert_verdicts(
            r4_peak_spread,
            &[(2.999, Fail), (3.0, Pass), (12.0, Pass), (12.001, Fail)],
        );
    }

    // AC: MP-11.1
    #[test]
    fn a_limit_from_a_file_is_passed_up_to_itself() {
        let limit = 60.895 / 2.0;
        assert_eq!(at_most(limit, limit), Pass);
        assert_eq!(at_most(limit.next_up(), limit), Fail);
    }
}
