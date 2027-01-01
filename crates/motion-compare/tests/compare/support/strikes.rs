//! A synthetic results file with the shape of `docs/results/r4.json`, as `motion eval strike` writes
//! it. Nothing in it was measured: every number is made up.
//!
//! The values of the policy over all strikes pass every limit. Those of the other controller, of the
//! bands of the notice and of the other hand would not, so a rule that reads one of them gives
//! another verdict.
//!
//! The tests of `motion compare` include this file too, so it holds only what they also need.

use motion_formats::results::{Measure, Question, Results};

use super::results::{Files, conditions_of, text};

/// R4: 100 strikes of each controller.
pub fn r4() -> Results {
    let mut values = of_controller("policy", [99.0, 92.0, 6.3]);
    values.extend(of_controller("no_learning", [8.0, 21.0, 30.0]));
    // Another level and factor than those of the synthetic R3.
    for (name, value) in [("level", 3.0), ("helper_factor", 0.3)] {
        values.push(Measure {
            name: name.to_owned(),
            value,
            unit: "1".to_owned(),
            conditions: conditions_of(&[("run", text("runs/synthetic-strike"))]),
        });
    }
    let mut results = Files::valid().r2;
    results.question = Some(Question::R4);
    "synthetic, not a measurement: motion eval R4".clone_into(&mut results.command);
    results.commit = "5".repeat(40);
    results.seeds = vec![12_000, 3];
    results.values = values;
    results
}

/// The strikes on target, those on time and the spread of the right hand, among the values that no
/// rule may read.
fn of_controller(controller: &str, [on_target, on_time, spread]: [f64; 3]) -> Vec<Measure> {
    let value = |name: &str, value: f64, unit: &str, more: &[(&str, &str)]| {
        let mut point = vec![("controller", text(controller))];
        point.extend(more.iter().map(|(name, value)| (*name, text(value))));
        Measure {
            name: name.to_owned(),
            value,
            unit: unit.to_owned(),
            conditions: conditions_of(&point),
        }
    };
    let counts = |numbers: [f64; 3], more: &[(&str, &str)]| {
        let names = ["strikes_due", "strikes_on_target", "strikes_on_time"];
        let values = names.into_iter().zip(numbers);
        values
            .map(|(name, number)| value(name, number, "count", more))
            .collect::<Vec<_>>()
    };
    let mut values = vec![
        value("broken_episodes", 0.0, "count", &[]),
        value(
            "peak_limb_speed_spread",
            40.0,
            "%",
            &[("part", "left_hand")],
        ),
        value(
            "peak_limb_speed_spread",
            spread,
            "%",
            &[("part", "right_hand")],
        ),
    ];
    values.extend(counts([100.0, on_target, on_time], &[]));
    for band in ["7-12", "13-24", "25-36"] {
        values.extend(counts([33.0, 32.0, 30.0], &[("notice", band)]));
    }
    values
}
