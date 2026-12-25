//! The values of a sweep (§5.6) and what tells them apart.

use std::collections::BTreeMap;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::Measure;
use motion_formats::scene::Scene;
use motion_metrics::{MetricsError, Totals};

use super::best::{self, Best};
use super::setting::Setting;
use crate::error::DriveError;

/// The mean peak speed of the strikes of a part, as the metrics call it, in m/s.
const PEAK: &str = "peak_limb_speed";

/// The values of `totals` at `setting`, those of the scene called `scene` if there is one.
///
/// # Errors
/// [`MetricsError::ReservedCondition`], which no setting causes.
pub(super) fn of_totals(
    totals: &Totals,
    setting: &Setting,
    scene: Option<&str>,
) -> Result<Vec<Measure>, MetricsError> {
    totals.measures(&Conditions::new(conditions(setting, scene)))
}

/// The two numbers about the whole grid, whose values are `points`; the second only when a setting
/// is usable.
pub(super) fn of_grid(points: &[Vec<Measure>], best: Best) -> Vec<Measure> {
    let measure = |name: &str, value, unit: &str| Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions: None,
    };
    let usable = u32::try_from(best.usable).unwrap_or(u32::MAX);
    let share = points
        .get(best.index)
        .filter(|_| best.usable > 0)
        .and_then(|point| best::value(point, "helper_share"));
    [measure("usable_settings", f64::from(usable), "count")]
        .into_iter()
        .chain(share.map(|share| measure("best_helper_share", share, "%")))
        .collect()
}

/// The peak of the punch clip alone and, when a punch of `part` in `punches` hit, the peak of the
/// doll over it. `scene` is that of the values in `punches`.
pub(super) fn of_clip_peak(
    clip_peak: f64,
    punches: &[Measure],
    setting: &Setting,
    scene: &str,
    part: &str,
) -> Vec<Measure> {
    let of_part = ("part".to_owned(), ConditionValue::Text(part.to_owned()));
    let conditions: BTreeMap<_, _> = conditions(setting, Some(scene))
        .into_iter()
        .chain([of_part])
        .collect();
    let measure = |name: &str, value, unit: &str| Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions: Some(Conditions::new(conditions.clone())),
    };
    let share = peak(punches, part).map(|doll| 100.0 * doll / clip_peak);
    [measure("clip_peak_limb_speed", clip_peak, "m/s")]
        .into_iter()
        .chain(share.map(|share| measure("peak_limb_speed_share", share, "%")))
        .collect()
}

/// The peak speed of the strikes of `part` in `measures`; none when it has no strike.
pub(super) fn peak(measures: &[Measure], part: &str) -> Option<f64> {
    let is_of_part = |measure: &Measure| {
        let given = measure.conditions.as_ref().and_then(|c| c.get("part"));
        matches!(given, Some(ConditionValue::Text(name)) if name == part)
    };
    let found = measures.iter().find(|m| m.name == PEAK && is_of_part(m));
    found.map(|m| m.value)
}

/// The error of an episode of `scene` that the metrics refuse.
pub(super) fn unmeasurable(scene: &Scene, source: MetricsError) -> DriveError {
    DriveError::Metrics {
        scene: scene.name.clone(),
        source,
    }
}

fn conditions(setting: &Setting, scene: Option<&str>) -> BTreeMap<String, ConditionValue> {
    let scene = scene.map(|name| ("scene".to_owned(), ConditionValue::Text(name.to_owned())));
    setting.conditions().into_iter().chain(scene).collect()
}
