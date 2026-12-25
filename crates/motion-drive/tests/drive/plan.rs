//! The plan file of a sweep (§5.6) and the grid it makes. The plans are written here.

use motion_drive::DriveError;
use motion_drive::sweep::{Plan, Setting};
use motion_formats::conditions::ConditionValue;
use motion_formats::scene::HelperSettings;

const PLAN: &str = r#"(
    version: 1,
    grid_scenes: ["scenes/a.scene.ron", "scenes/b.scene.ron"],
    other_scenes: ["scenes/c.scene.ron"],
    punch: (scene: "scenes/p.scene.ron", part: "right_hand", first_start: 60, starts: 100),
    grid: (
        hip_height: [0.9, 1.0],
        stiffness: [2000.0, 10000.0],
        damping_per_stiffness: 0.1,
        max_up_force: [300.0, 500.0, 700.0],
        max_side_force: [200.0, 400.0],
        max_upright_torque: [250.0, 450.0],
    ),
)"#;

fn parse(text: &str) -> Plan {
    Plan::parse(text).expect("the plan is valid")
}

/// The text of the error of `PLAN` with `from` replaced by `to`.
fn refused(from: &str, to: &str) -> String {
    assert!(PLAN.contains(from), "`{from}` is not in the plan");
    match Plan::parse(&PLAN.replace(from, to)) {
        Err(e @ DriveError::Plan { .. }) => e.to_string(),
        other => panic!("expected a plan error, got {other:?}"),
    }
}

#[test]
fn a_small_plan_parses() {
    let plan = parse(PLAN);
    assert_eq!(plan.version, 1);
    assert_eq!(plan.punch.part, "right_hand");
    assert_eq!((plan.punch.first_start, plan.punch.starts), (60, 100));
    assert_eq!(plan.grid.stiffness, vec![2000.0, 10000.0]);
}

#[test]
fn the_fixed_scenes_are_the_grid_the_others_and_the_punch() {
    let plan = parse(PLAN);
    assert_eq!(
        plan.scenes(),
        [
            "scenes/a.scene.ron",
            "scenes/b.scene.ron",
            "scenes/c.scene.ron",
            "scenes/p.scene.ron"
        ]
    );
}

#[test]
fn the_settings_come_in_the_order_of_the_grid() {
    let grid = parse(PLAN).grid;
    let mut expected = Vec::new();
    for &hip in &grid.hip_height {
        for &stiff in &grid.stiffness {
            for &up in &grid.max_up_force {
                for &side in &grid.max_side_force {
                    for &torque in &grid.max_upright_torque {
                        expected.push((hip, stiff, up, side, torque));
                    }
                }
            }
        }
    }
    let got: Vec<_> = grid
        .settings()
        .iter()
        .map(|s| {
            (
                s.hip_height,
                s.stiffness,
                s.max_up_force,
                s.max_side_force,
                s.max_upright_torque,
            )
        })
        .collect();
    assert_eq!(got.len(), 2 * 2 * 3 * 2 * 2);
    assert_eq!(got, expected);
    // The innermost loop is the torque, the outermost the hip height.
    assert_eq!(got[1].4, 450.0);
    assert_eq!(got[24].0, 1.0);
}

#[test]
fn damping_is_stiffness_times_the_ratio() {
    for s in parse(PLAN).grid.settings() {
        assert!((s.damping - s.stiffness * 0.1).abs() < 1e-9, "{s:?}");
    }
    let s = &parse(PLAN).grid.settings()[12];
    assert!((s.stiffness - 10000.0).abs() < 1e-9 && (s.damping - 1000.0).abs() < 1e-9);
}

#[test]
fn one_value_per_setting_gives_one_setting() {
    let text = PLAN
        .replace("[0.9, 1.0]", "[0.95]")
        .replace("[2000.0, 10000.0]", "[10000.0]")
        .replace("[300.0, 500.0, 700.0]", "[500.0]")
        .replace("[200.0, 400.0]", "[400.0]")
        .replace("[250.0, 450.0]", "[400.0]");
    let settings = parse(&text).grid.settings();
    assert_eq!(settings.len(), 1);
    assert_eq!(settings[0].max_up_force, 500.0);
}

#[test]
fn a_setting_makes_the_helper_and_keeps_the_other_springs_of_the_scene() {
    let scene = HelperSettings {
        hip_height: 1.5,
        stiffness: 1.0,
        damping: 2.0,
        side_stiffness: 2000.0,
        side_damping: 200.0,
        upright_stiffness: 1000.0,
        upright_damping: 20.0,
        max_up_force: 9.0,
        max_side_force: 8.0,
        max_upright_torque: 7.0,
    };
    let setting = Setting {
        hip_height: 0.95,
        stiffness: 10000.0,
        damping: 1000.0,
        max_up_force: 500.0,
        max_side_force: 400.0,
        max_upright_torque: 300.0,
    };
    let helper = setting.helper(&scene);
    assert!((helper.hip_height - 0.95).abs() < 1e-6);
    assert_eq!((helper.stiffness, helper.damping), (10000.0, 1000.0));
    assert_eq!(
        (
            helper.max_up_force,
            helper.max_side_force,
            helper.max_upright_torque
        ),
        (500.0, 400.0, 300.0)
    );
    assert_eq!(
        (helper.side_stiffness, helper.side_damping),
        (2000.0, 200.0)
    );
    assert_eq!(
        (helper.upright_stiffness, helper.upright_damping),
        (1000.0, 20.0)
    );
}

#[test]
fn the_conditions_are_the_five_settings_as_f64() {
    let setting = Setting {
        hip_height: 0.9,
        stiffness: 2000.0,
        damping: 200.0,
        max_up_force: 300.0,
        max_side_force: 400.0,
        max_upright_torque: 450.0,
    };
    let c = setting.conditions();
    let number = |k: &str| match c.get(k) {
        Some(ConditionValue::Number(n)) => *n,
        other => panic!("`{k}`: {other:?}"),
    };
    assert_eq!(c.len(), 5);
    assert_eq!(number("hip_height"), 0.9);
    assert_eq!(number("stiffness"), 2000.0);
    assert_eq!(number("max_up_force"), 300.0);
    assert_eq!(number("max_side_force"), 400.0);
    assert_eq!(number("max_upright_torque"), 450.0);
}

#[test]
fn an_unknown_key_is_refused_at_every_level() {
    for (from, to, key) in [
        ("version: 1,", "version: 1, extra: 1,", "extra"),
        ("starts: 100)", "starts: 100, extra: 1)", "extra"),
        (
            "damping_per_stiffness: 0.1,",
            "damping_per_stiffness: 0.1, extra: [1.0],",
            "extra",
        ),
    ] {
        let text = refused(from, to);
        assert!(text.contains(key), "{text}");
    }
}

#[test]
fn text_after_the_value_is_refused() {
    let text = format!("{PLAN} 5");
    assert!(matches!(Plan::parse(&text), Err(DriveError::Plan { .. })));
}

#[test]
fn a_version_other_than_1_is_refused() {
    let text = refused("version: 1", "version: 2");
    assert!(text.contains("version"), "{text}");
}

#[test]
fn empty_lists_are_refused_with_their_key() {
    for (from, key) in [
        ("[0.9, 1.0]", "hip_height"),
        ("[2000.0, 10000.0]", "stiffness"),
        ("[300.0, 500.0, 700.0]", "max_up_force"),
        ("[200.0, 400.0]", "max_side_force"),
        ("[250.0, 450.0]", "max_upright_torque"),
        (
            "[\"scenes/a.scene.ron\", \"scenes/b.scene.ron\"]",
            "grid_scenes",
        ),
    ] {
        let text = refused(from, "[]");
        assert!(text.contains(key), "{key}: {text}");
    }
}

#[test]
fn negative_and_not_finite_values_are_refused() {
    for (to, why) in [("-1.0", "negative"), ("inf", "finite"), ("NaN", "finite")] {
        let text = refused("[300.0, 500.0, 700.0]", &format!("[300.0, {to}]"));
        assert!(
            text.contains("max_up_force[1]") && text.contains(why),
            "{text}"
        );
    }
    assert!(refused("0.1,", "-0.1,").contains("damping_per_stiffness"));
}

#[test]
fn a_value_too_big_for_f32_is_refused() {
    let text = refused("[2000.0, 10000.0]", "[2000.0, 1e300]");
    assert!(text.contains("stiffness[1]"), "{text}");
    // Each value fits, but their product does not.
    let text = refused("0.1,", "1e300,");
    assert!(text.contains("damping"), "{text}");
}

#[test]
fn the_same_value_twice_is_refused() {
    let text = refused("[200.0, 400.0]", "[200.0, 200.0]");
    assert!(text.contains("max_side_force[1]"), "{text}");
}

#[test]
fn the_punch_starts_are_checked() {
    assert!(refused("starts: 100", "starts: 0").contains("starts"));
    let text = refused(
        "first_start: 60, starts: 100",
        "first_start: 4294967290, starts: 10",
    );
    assert!(text.contains("first_start"), "{text}");
    // The last start is exactly u32::MAX - 1 + 1: 4294967195 + 100 = u32::MAX.
    let ok = PLAN.replace("first_start: 60", "first_start: 4294967195");
    assert!(Plan::parse(&ok).is_ok());
    assert!(refused("part: \"right_hand\"", "part: \"\"").contains("punch.part"));
}

#[test]
fn a_scene_listed_twice_is_refused_across_the_lists() {
    let text = refused("[\"scenes/c.scene.ron\"]", "[\"scenes/a.scene.ron\"]");
    assert!(text.contains("other_scenes[0]"), "{text}");
    let text = refused(
        "scene: \"scenes/p.scene.ron\"",
        "scene: \"scenes/c.scene.ron\"",
    );
    assert!(text.contains("punch.scene"), "{text}");
}

#[test]
fn a_scene_path_must_be_plain_and_relative() {
    for bad in [
        "",
        "/abs/a.ron",
        "C:/a.ron",
        "../a.ron",
        "scenes/../a.ron",
        "scenes\\\\a.ron",
    ] {
        let text = refused("\"scenes/c.scene.ron\"", &format!("\"{bad}\""));
        assert!(text.contains("other_scenes[0]"), "`{bad}`: {text}");
    }
}

#[test]
fn every_broken_rule_is_reported_at_once() {
    let text = PLAN
        .replace("version: 1", "version: 3")
        .replace("starts: 100", "starts: 0");
    let message = Plan::parse(&text).expect_err("refused").to_string();
    assert!(
        message.contains("version") && message.contains("starts"),
        "{message}"
    );
}
