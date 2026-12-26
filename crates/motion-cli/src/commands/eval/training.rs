//! The three training values of a results file, the same for every task: how fast the run trained,
//! up to the checkpoint that was played (spec §5.9 and Decision 9).

use std::collections::BTreeMap;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::Measure;

use super::run_folder::RunFolder;

/// A count as a float, for the values and conditions of a results file.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts of steps and episodes, far below 2^53"
)]
#[must_use]
pub fn float(count: u64) -> f64 {
    count as f64
}

/// `train_steps_per_second`, `train_collect_steps_per_second` and `train_env_steps`, in this order.
/// Their conditions are `base` and what the training ran on: `num_envs`, `device` and
/// `torch_threads`.
#[must_use]
pub fn training_values<S>(
    base: &BTreeMap<String, ConditionValue>,
    folder: &RunFolder<S>,
) -> Vec<Measure> {
    let mut map = base.clone();
    map.insert(
        "num_envs".to_owned(),
        ConditionValue::Number(float(folder.num_envs)),
    );
    map.insert(
        "device".to_owned(),
        ConditionValue::Text(folder.device.clone()),
    );
    map.insert(
        "torch_threads".to_owned(),
        ConditionValue::Number(float(folder.torch_threads)),
    );
    let conditions = Some(Conditions::new(map));
    let training = folder.training;
    let measure = |name: &str, value: f64, unit: &str| Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions: conditions.clone(),
    };
    vec![
        measure(
            "train_steps_per_second",
            training.steps_per_second,
            "steps/s",
        ),
        measure(
            "train_collect_steps_per_second",
            training.collect_steps_per_second,
            "steps/s",
        ),
        measure("train_env_steps", float(training.env_steps), "count"),
    ]
}
