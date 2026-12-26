//! The best setting of a sweep that was run before, found again in its results (§5.6).

use motion_formats::conditions::Conditions;
use motion_formats::results::{Measure, Question, Results};

use super::best::{Best, best, value};
use super::plan::Plan;
use super::setting::Setting;
use crate::error::DriveError;

/// The best setting of a finished sweep and the share of help it needed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BestOfResults {
    /// The setting.
    pub setting: Setting,
    /// Its `helper_share`, in % of the weight, as the results record it.
    pub helper_share: f64,
}

/// The best setting of `results` by the rule of P08 §5.6, over the settings of `plan`'s grid.
///
/// The values of a setting are those whose conditions are exactly the setting's; a value with one
/// more condition, such as a `scene`, belongs to a fixed scene and is left out.
///
/// # Errors
/// [`DriveError::R1Results`] for results of another question, a setting of the grid without
/// values, no setting that stays up and keeps pace, and a `best_helper_share` that is absent or
/// is not, bit for bit, the share of the best setting.
pub fn best_of_results(results: &Results, plan: &Plan) -> Result<BestOfResults, DriveError> {
    if results.question != Some(Question::R1) {
        return refuse(format!("their question is {:?}, not R1", results.question));
    }
    let settings = plan.grid.settings();
    let points = settings
        .iter()
        .map(|setting| point_of(results, setting))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(Best { index, usable }) = best(&points) else {
        return refuse("the plan has no setting".to_owned());
    };
    let share = value(&points[index], "helper_share").filter(|_| usable > 0);
    let Some(helper_share) = share else {
        return refuse("no setting of the grid stays up and keeps pace".to_owned());
    };
    let recorded = results
        .values
        .iter()
        .find(|m| m.name == "best_helper_share" && m.conditions.is_none())
        .map(|m| m.value);
    match recorded {
        None => refuse("`best_helper_share` is not in them".to_owned()),
        Some(recorded) if recorded.to_bits() != helper_share.to_bits() => refuse(format!(
            "`best_helper_share` is {recorded}, but the best setting's `helper_share` is {helper_share}"
        )),
        Some(_) => Ok(BestOfResults {
            setting: settings[index],
            helper_share,
        }),
    }
}

/// The values of the grid point `setting`; it is an error to have none.
fn point_of(results: &Results, setting: &Setting) -> Result<Vec<Measure>, DriveError> {
    let wanted = Conditions::new(setting.conditions());
    let point: Vec<Measure> = results
        .values
        .iter()
        .filter(|m| m.conditions.as_ref() == Some(&wanted))
        .cloned()
        .collect();
    if point.is_empty() {
        return refuse(format!("the setting {setting:?} has no values"));
    }
    Ok(point)
}

fn refuse<T>(problem: String) -> Result<T, DriveError> {
    Err(DriveError::R1Results { problem })
}
