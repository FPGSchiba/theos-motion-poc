//! The settings of the standing task: both ways of reading them, and what they refuse.

use std::path::Path;

use motion_tasks::standing::settings::{LIMITS, Settings};
use motion_tasks::{Range, StepRange};

const CONFIG: &str = include_str!("../../../../configs/standing.toml");

fn table_of(text: &str) -> toml::Table {
    text.parse().expect("test config parses")
}

/// The `[env.args.settings]` table of a whole config.
fn settings_table(text: &str) -> toml::Table {
    let mut table = table_of(text);
    let Some(toml::Value::Table(env)) = table.remove("env") else {
        panic!("no env")
    };
    let Some(toml::Value::Table(mut args)) = env.get("args").cloned() else {
        panic!("no args")
    };
    let Some(toml::Value::Table(settings)) = args.remove("settings") else {
        panic!("no settings")
    };
    settings
}

fn json_of(table: &toml::Table) -> String {
    let value: serde_json::Value = serde_json::to_value(table).expect("toml to json");
    value.to_string()
}

/// The config with one line of the settings replaced.
fn config_with(from: &str, to: &str) -> String {
    assert!(CONFIG.contains(from), "the config has no `{from}`");
    CONFIG.replacen(from, to, 1)
}

fn refused_config(from: &str, to: &str) -> String {
    Settings::from_training_config(&config_with(from, to))
        .expect_err("must be refused")
        .to_string()
}

fn refused_json(table: &toml::Table) -> String {
    Settings::from_json(&json_of(table))
        .expect_err("must be refused")
        .to_string()
}

// AC: MP-09.1
#[test]
fn the_config_parses_both_ways_to_the_same_settings() {
    let from_config = Settings::from_training_config(CONFIG).expect("config");
    let from_json = Settings::from_json(&json_of(&settings_table(CONFIG))).expect("json");
    assert_eq!(from_config, from_json);
    assert_eq!(from_config.body, "bodies/human.body.ron");
    assert!((from_config.episode_seconds - 20.0).abs() < f64::EPSILON);
    assert_eq!(from_config.friction, Range::new(0.4, 1.2));
    assert_eq!(from_config.mass_scale, Range::new(0.85, 1.15));
    assert_eq!(from_config.motor_scale, Range::new(0.85, 1.15));
    assert_eq!(from_config.delay_steps, StepRange::new(0, 2));
    assert_eq!(from_config.shove_speed, Range::new(0.3, 1.5));
    assert_eq!(from_config.shove_interval, Range::new(3.0, 8.0));
    let w = &from_config.reward;
    assert_eq!(
        (w.alive, w.upright, w.height, w.still),
        (1.0, 2.0, 2.0, 0.1)
    );
    assert_eq!((w.pose, w.action_rate, w.fall), (0.05, 0.01, 50.0));
}

// AC: MP-09.1
#[test]
fn the_config_is_the_limits_of_the_ac() {
    let s = Settings::from_training_config(CONFIG).expect("config");
    assert_eq!(s.friction, LIMITS.friction);
    assert_eq!(s.delay_steps, LIMITS.delay_steps);
    assert_eq!(s.shove_interval, LIMITS.shove_interval);
}

// AC: MP-09.1
#[test]
fn an_unknown_key_is_refused_by_name() {
    let message = refused_config("friction = [0.4, 1.2]", "frictoin = [0.4, 1.2]");
    assert!(message.contains("frictoin"), "{message}");
    let message = refused_config("fall = 50.0", "fall = 50.0\nextra = 1.0");
    assert!(message.contains("extra"), "{message}");
    let mut table = settings_table(CONFIG);
    table.insert("frictoin".into(), toml::Value::Float(1.0));
    assert!(refused_json(&table).contains("frictoin"));
}

// AC: MP-09.1
#[test]
fn a_missing_key_is_refused_by_name() {
    let message = refused_config("shove_speed = [0.3, 1.5]\n", "");
    assert!(message.contains("shove_speed"), "{message}");
    let message = refused_config("fall = 50.0\n", "");
    assert!(message.contains("fall"), "{message}");
    let mut table = settings_table(CONFIG);
    table.remove("shove_speed");
    assert!(refused_json(&table).contains("shove_speed"));
}

// AC: MP-09.1
#[test]
fn a_range_wider_than_the_ac_is_refused_by_name() {
    for (from, to, key) in [
        ("friction = [0.4, 1.2]", "friction = [0.3, 1.2]", "friction"),
        (
            "delay_steps = [0, 2]",
            "delay_steps = [0, 3]",
            "delay_steps",
        ),
        (
            "shove_interval = [3.0, 8.0]",
            "shove_interval = [2.0, 8.0]",
            "shove_interval",
        ),
        (
            "mass_scale = [0.85, 1.15]",
            "mass_scale = [0.85, 1.2]",
            "mass_scale",
        ),
        (
            "motor_scale = [0.85, 1.15]",
            "motor_scale = [0.8, 1.15]",
            "motor_scale",
        ),
        (
            "shove_speed = [0.3, 1.5]",
            "shove_speed = [0.3, 1.6]",
            "shove_speed",
        ),
    ] {
        let message = refused_config(from, to);
        assert!(message.contains(key), "{message}");
    }
}

// AC: MP-09.1
#[test]
fn a_bad_range_is_refused() {
    let message = refused_config("friction = [0.4, 1.2]", "friction = [0.5, 0.4]");
    assert!(message.contains("friction"), "{message}");
    let message = refused_config("friction = [0.4, 1.2]", "friction = [0.4, nan]");
    assert!(message.contains("friction"), "{message}");
}

// AC: MP-09.1
#[test]
fn a_narrower_range_is_accepted() {
    let s = Settings::from_training_config(&config_with(
        "friction = [0.4, 1.2]",
        "friction = [0.6, 0.6]",
    ))
    .expect("narrower");
    assert_eq!(s.friction, Range::new(0.6, 0.6));
}

// AC: MP-09.1
#[test]
fn a_bad_weight_is_refused_by_name() {
    let message = refused_config("fall = 50.0", "fall = nan");
    assert!(message.contains("reward.fall"), "{message}");
    let message = refused_config("pose = 0.05", "pose = -0.05");
    assert!(message.contains("reward.pose"), "{message}");
}

// AC: MP-09.1
#[test]
fn the_episode_is_a_whole_number_of_steps() {
    let s = Settings::from_training_config(CONFIG).expect("config");
    assert_eq!(s.episode_steps(60).expect("20 s"), 1200);
    let odd = Settings::from_training_config(&config_with(
        "episode_seconds = 20",
        "episode_seconds = 20.01",
    ))
    .expect("parses");
    let message = odd.episode_steps(60).expect_err("not whole").to_string();
    assert!(message.contains("episode_seconds"), "{message}");
}

// AC: MP-09.1
#[test]
fn the_config_file_is_where_the_commands_look() {
    assert!(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../configs/standing.toml")
            .is_file()
    );
}
