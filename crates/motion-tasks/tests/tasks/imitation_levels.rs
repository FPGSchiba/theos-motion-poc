//! The levels of the imitation task (spec §5.5): the twelve of the config and the rules a list obeys.

use motion_tasks::Range;
use motion_tasks::imitation::levels::{self, Level};

use crate::imitation_settings::{committed, key_of};

fn level(ground: [f64; 2], shove: Option<[f64; 2]>, factor: f64) -> Level {
    Level {
        ground_height: Range::new(ground[0], ground[1]),
        shove_speed: shove.map(|[low, high]| Range::new(low, high)),
        helper_factor: factor,
    }
}

fn key_of_levels(levels: &[Level]) -> String {
    key_of(levels::check(levels).expect_err("must be refused"))
}

// AC: MP-10.2
#[test]
fn the_twelve_levels_are_those_of_the_spec() {
    let levels = committed().levels;
    let flat = [0.02, 0.05];
    let shoves = Some([0.3, 1.5]);
    let factors = [1.0, 1.0, 1.0, 1.0, 1.0, 0.8, 0.6, 0.45, 0.3, 0.2, 0.1, 0.0];
    let mut want = vec![
        level([0.0, 0.0], None, 1.0),
        level([0.0, 0.025], None, 1.0),
        level(flat, None, 1.0),
        level(flat, Some([0.3, 0.8]), 1.0),
    ];
    want.extend(factors[4..].iter().map(|&f| level(flat, shoves, f)));
    assert_eq!(levels.len(), 12);
    assert_eq!(levels, want);
    for (level, factor) in levels.iter().zip(factors) {
        assert!((level.helper_factor - factor).abs() < 1e-12);
    }
    levels::check(&levels).expect("the levels of the spec are valid");
}

// AC: MP-10.2
#[test]
fn a_list_that_breaks_a_rule_is_refused() {
    let first = level([0.0, 0.0], None, 1.0);
    assert_eq!(key_of_levels(&[]), "levels");
    assert_eq!(
        key_of_levels(&[first, level([0.0, 0.06], None, 1.0)]),
        "levels[1].ground_height"
    );
    assert_eq!(
        key_of_levels(&[first, level([0.0, 0.0], Some([0.2, 1.0]), 1.0)]),
        "levels[1].shove_speed"
    );
    assert_eq!(
        key_of_levels(&[first, level([0.0, 0.0], Some([0.3, 1.6]), 1.0)]),
        "levels[1].shove_speed"
    );
    assert_eq!(
        key_of_levels(&[
            first,
            level([0.0, 0.05], None, 1.0),
            level([0.0, 0.04], None, 1.0)
        ]),
        "levels[2].ground_height"
    );
    let shoved = level([0.0, 0.0], Some([0.3, 1.5]), 1.0);
    assert_eq!(
        key_of_levels(&[first, shoved, level([0.0, 0.0], Some([0.3, 1.0]), 1.0)]),
        "levels[2].shove_speed"
    );
    // Leaving `shove_speed` out after a level with shoves is a fall to 0.
    assert_eq!(
        key_of_levels(&[first, shoved, level([0.0, 0.0], None, 1.0)]),
        "levels[2].shove_speed"
    );
    assert_eq!(
        key_of_levels(&[
            first,
            level([0.0, 0.0], None, 0.5),
            level([0.0, 0.0], None, 0.6)
        ]),
        "levels[2].helper_factor"
    );
    assert_eq!(
        key_of_levels(&[level([0.0, 0.0], None, 0.9)]),
        "levels[0].helper_factor"
    );
    assert_eq!(
        key_of_levels(&[first, level([0.0, 0.0], None, 1.1)]),
        "levels[1].helper_factor"
    );
    // A single level at 1.1 is not a "rises" case: the range rule names it.
    let message = |factor: f64| {
        levels::check(&[level([0.0, 0.0], None, factor)])
            .expect_err("refused")
            .to_string()
    };
    assert!(
        message(1.1).contains("not a number from 0 to 1"),
        "{}",
        message(1.1)
    );
    assert!(message(f64::NAN).contains("not a number from 0 to 1"));
    assert_eq!(
        key_of_levels(&[first, level([0.0, 0.0], None, -0.1)]),
        "levels[1].helper_factor"
    );
}

// AC: MP-10.2
#[test]
fn a_level_scales_the_three_limits_of_the_helper_only() {
    let settings = committed();
    let full = settings.helper;
    let level = settings.levels[7];
    let helper = level.helper(&full).expect("a helper at factor 0.45");
    assert!((f64::from(helper.max_up_force) - 450.0 * 0.45).abs() < 1e-3);
    assert!((f64::from(helper.max_side_force) - 400.0 * 0.45).abs() < 1e-3);
    assert!((f64::from(helper.max_upright_torque) - 400.0 * 0.45).abs() < 1e-3);
    let mut same = helper;
    same.max_up_force = full.max_up_force;
    same.max_side_force = full.max_side_force;
    same.max_upright_torque = full.max_upright_torque;
    assert_eq!(same, full);
    assert_eq!(settings.levels[0].helper(&full), Some(full));
    assert_eq!(settings.levels[11].helper(&full), None);
}
