//! The values of R4 (P12 spec, §5.8): per controller everything P07 computes, how the strikes did
//! against their targets, and three counts per band of the notice; then the values about the
//! checkpoint.

use std::ops::RangeInclusive;

use motion_formats::conditions::Conditions;
use motion_formats::results::Measure;
use motion_metrics::{Aimed, MetricsError, Totals, aim_counts, aim_measures};

use super::play::{Controller, Played};
use crate::commands::eval::tracked::{Checkpoint, checkpoint_values};
use crate::commands::eval::training::{conditions, text};

/// The bands of the notice, in steps, as the condition `notice` names them. Every notice of a strike
/// of R4 is in one of them.
const BANDS: [(&str, RangeInclusive<u32>); 3] =
    [("7-12", 7..=12), ("13-24", 13..=24), ("25-36", 25..=36)];

/// The values of `played`: those of the policy, then those of the doll without learning, and at last
/// those about the `checkpoint`.
///
/// # Errors
/// [`MetricsError::ReservedCondition`], which these conditions do not cause.
pub fn measures<S>(
    played: &[Played],
    steps_per_second: u32,
    checkpoint: &Checkpoint<'_, S>,
) -> Result<Vec<Measure>, MetricsError> {
    let mut values = Vec::new();
    for controller in [Controller::Policy, Controller::NoLearning] {
        // In the order of the episodes, so that a sum does not depend on the threads.
        let (totals, aimed): (Vec<Totals>, Vec<Aimed>) = played
            .iter()
            .filter(|p| p.controller == controller)
            .map(|p| (p.totals.clone(), p.aimed.clone()))
            .unzip();
        let sum = totals
            .into_iter()
            .fold(Totals::default(), |all, one| all + one);
        let base = conditions([("controller", text(controller.name()))]);
        let of_all = Conditions::new(base.clone());
        values.extend(sum.measures(&of_all)?);
        values.extend(aim_measures(&aimed, steps_per_second, &of_all));
        for (name, band) in BANDS {
            let mut of_band = base.clone();
            of_band.insert("notice".to_owned(), text(name));
            let told = |a: &&Aimed| band.contains(&a.notice_steps);
            let aimed: Vec<Aimed> = aimed.iter().filter(told).cloned().collect();
            values.extend(aim_counts(&aimed, &Conditions::new(of_band)));
        }
    }
    values.extend(checkpoint_values(checkpoint));
    Ok(values)
}

#[cfg(test)]
mod tests {
    use motion_tasks::strike::settings::NOTICE;

    use super::*;

    // AC: MP-12.2
    #[test]
    fn every_notice_is_in_one_band() {
        for notice in NOTICE.low..=NOTICE.high {
            let bands = BANDS.iter().filter(|(_, band)| band.contains(&notice));
            assert_eq!(bands.count(), 1, "{notice}");
        }
        for (name, band) in BANDS {
            assert_eq!(name, format!("{}-{}", band.start(), band.end()));
        }
    }
}
