//! The settings and levels of the imitation task: the committed config, and what they refuse.

use motion_drive::sweep::{Plan, best_of_results};
use motion_formats::results;
use motion_formats::scene;
use motion_tasks::imitation::levels::{self, Level};
use motion_tasks::imitation::settings::{Request, Settings};
use motion_tasks::{Range, TaskError};
use serde_json::{Value, json};

use crate::synthetic::root;

const CONFIG: &str = include_str!("../../../../configs/imitation.toml");

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).expect("a file of the repository")
}

/// The `[env.args.settings]` table of the committed config, as JSON.
fn settings_json() -> Value {
    let table: toml::Table = CONFIG.parse().expect("the config parses");
    let value = serde_json::to_value(table).expect("toml to json");
    value["env"]["args"]["settings"].clone()
}

fn request_json(settings: &Value) -> String {
    let mut value = settings.clone();
    value["curriculum"] = json!({"level": 3, "levels": 12});
    value.to_string()
}

fn key_of(error: TaskError) -> String {
    match error {
        TaskError::Settings { key, .. } => key,
        other => panic!("not a settings error: {other}"),
    }
}

/// The key a settings JSON is refused at, after `edit`.
fn refused(edit: impl FnOnce(&mut Value)) -> String {
    let mut value = settings_json();
    edit(&mut value);
    key_of(Settings::from_json(&value.to_string()).expect_err("must be refused"))
}

fn at<'a>(value: &'a mut Value, pointer: &str) -> &'a mut Value {
    value.pointer_mut(pointer).expect("the key is there")
}

fn remove(value: &mut Value, parent: &str, key: &str) {
    at(value, parent)
        .as_object_mut()
        .expect("an object")
        .remove(key);
}

fn put(value: &mut Value, parent: &str, key: &str, to: Value) {
    at(value, parent)
        .as_object_mut()
        .expect("an object")
        .insert(key.to_owned(), to);
}

fn committed() -> Settings {
    Settings::from_training_config(CONFIG).expect("the config is valid")
}

// AC: MP-10.1
#[test]
fn the_config_has_the_values_of_the_spec_and_reads_both_ways() {
    let from_config = committed();
    let from_json = Settings::from_json(&settings_json().to_string()).expect("json");
    assert_eq!(from_config, from_json);
    assert_eq!(from_config.body, "bodies/human.body.ron");
    assert_eq!(from_config.data, "data");
    assert_eq!(from_config.clip, "clips/walk.clip.json");
    assert!((from_config.episode_seconds - 20.0).abs() < 1e-12);
    assert!((from_config.ground_size - 48.0).abs() < 1e-12);
    assert_eq!(from_config.friction, Range::new(0.6, 1.0));
    assert_eq!(from_config.mass_scale, Range::new(0.9, 1.1));
    assert_eq!(from_config.motor_scale, Range::new(0.9, 1.1));
    assert_eq!(
        (from_config.delay_steps.low, from_config.delay_steps.high),
        (0, 1)
    );
    assert_eq!(from_config.shove_interval, Range::new(3.0, 8.0));
    let lost = from_config.lost;
    assert!((lost.distance - 1.0).abs() < 1e-12);
    assert!((lost.below - 0.30).abs() < 1e-12);
    assert!((lost.angle - 1.0).abs() < 1e-12);
    // The terms of spec section 5.5: name, weight, sigma.
    #[expect(
        clippy::approx_constant,
        reason = "the spec's sigma is 3.14 rad/s, not π"
    )]
    let terms: [(&str, f64, Option<f64>); 14] = [
        ("root_position", 0.5, Some(0.3)),
        ("root_rotation", 0.5, Some(0.4)),
        ("joint_position", 1.5, Some(0.15)),
        ("body_rotation", 1.0, Some(0.4)),
        ("body_velocity", 1.0, Some(1.0)),
        ("body_angular_velocity", 0.5, Some(3.14)),
        ("end_effectors", 0.5, Some(0.10)),
        ("helper_up", 1.0, None),
        ("helper_side", 0.5, None),
        ("helper_torque", 0.25, None),
        ("foot_slide", 0.5, None),
        ("foot_scrape", 0.25, None),
        ("action_rate", 0.01, None),
        ("fall", 50.0, None),
    ];
    assert_eq!(from_config.reward.len(), terms.len());
    for (name, weight, sigma) in terms {
        let term = from_config.reward.get(name).expect(name);
        assert!((term.weight - weight).abs() < 1e-12, "{name} weight");
        match (term.sigma, sigma) {
            (Some(found), Some(want)) => assert!((found - want).abs() < 1e-12, "{name} sigma"),
            (None, None) => {}
            (found, want) => panic!("{name}: sigma {found:?}, expected {want:?}"),
        }
    }
}

// AC: MP-10.1
#[test]
fn the_helper_is_the_best_setting_of_r1_on_the_helper_of_walk_bumps_1() {
    let plan = Plan::parse(&read("scenes/r1.sweep.ron")).expect("the plan");
    let r1 = results::load(&read("docs/results/r1.json")).expect("the results of R1");
    let best = best_of_results(&r1, &plan).expect("a best setting");
    let walk = scene::load(&read("scenes/walk-bumps-1.scene.ron")).expect("the scene");
    let expected = best
        .setting
        .helper(&walk.helper.expect("the scene has a helper"));
    assert_eq!(committed().helper, expected);
}

// AC: MP-10.1
#[test]
fn the_hashes_are_those_of_the_files() {
    let settings = committed();
    let licences = read("data/LICENSES.md");
    let line = licences
        .lines()
        .find(|line| line.contains("`clips/walk.clip.json`"))
        .expect("the licence list has the walk");
    assert!(line.contains(&settings.clip_sha256), "{line}");
    let body = read("bodies/human.body.ron").replace("\r\n", "\n");
    let hash = motion_drive::clips::sha256_hex(body.as_bytes());
    assert_eq!(settings.body_sha256, hash);
}

// AC: MP-10.1
#[test]
fn an_unknown_and_a_missing_key_are_named_at_every_depth() {
    assert_eq!(
        refused(|v| put(v, "/lost", "anlge", json!(1.0))),
        "lost.anlge"
    );
    assert_eq!(refused(|v| remove(v, "/lost", "angle")), "lost.angle");
    assert_eq!(
        refused(|v| put(v, "/helper", "damping2", json!(1.0))),
        "helper.damping2"
    );
    assert_eq!(
        refused(|v| remove(v, "/helper", "damping")),
        "helper.damping"
    );
    assert_eq!(
        refused(|v| put(v, "/reward", "fall2", json!({"weight": 1.0}))),
        "reward.fall2"
    );
    assert_eq!(
        refused(|v| put(v, "/reward/fall", "extra", json!(1))),
        "reward.fall.extra"
    );
    assert_eq!(
        refused(|v| remove(v, "/levels/2", "helper_factor")),
        "levels[2].helper_factor"
    );
    assert_eq!(
        refused(|v| put(v, "/levels/2", "helper", json!(1))),
        "levels[2].helper"
    );
    assert_eq!(refused(|v| remove(v, "", "clip")), "clip");
    assert_eq!(refused(|v| put(v, "", "bodyy", json!("x"))), "bodyy");
}

// AC: MP-10.1
#[test]
fn a_missing_and_an_unknown_reward_term_are_refused() {
    assert_eq!(refused(|v| remove(v, "/reward", "fall")), "reward.fall");
    assert_eq!(
        refused(|v| put(v, "/reward", "jump", json!({"weight": 1.0}))),
        "reward.jump"
    );
}

// AC: MP-10.1
#[test]
fn sigma_is_given_exactly_for_the_tracking_terms() {
    assert_eq!(
        refused(|v| remove(v, "/reward/root_position", "sigma")),
        "reward.root_position.sigma"
    );
    assert_eq!(
        refused(|v| put(v, "/reward/fall", "sigma", json!(1.0))),
        "reward.fall.sigma"
    );
    assert_eq!(
        refused(|v| put(v, "/reward/root_position", "sigma", json!(0.0))),
        "reward.root_position.sigma"
    );
}

// AC: MP-10.1
#[test]
fn numbers_beyond_their_limits_are_refused_by_name() {
    assert_eq!(
        refused(|v| put(v, "", "friction", json!([0.3, 1.0]))),
        "friction"
    );
    assert_eq!(
        refused(|v| put(v, "", "mass_scale", json!([0.9, 1.2]))),
        "mass_scale"
    );
    assert_eq!(
        refused(|v| put(v, "", "motor_scale", json!([0.8, 1.1]))),
        "motor_scale"
    );
    assert_eq!(
        refused(|v| put(v, "", "delay_steps", json!([0, 3]))),
        "delay_steps"
    );
    assert_eq!(
        refused(|v| put(v, "", "shove_interval", json!([2.0, 8.0]))),
        "shove_interval"
    );
    assert_eq!(
        refused(|v| put(v, "", "episode_seconds", json!(0))),
        "episode_seconds"
    );
    assert_eq!(
        refused(|v| put(v, "/lost", "angle", json!(0))),
        "lost.angle"
    );
    assert_eq!(
        refused(|v| put(v, "/helper", "max_up_force", json!(-1.0))),
        "helper.max_up_force"
    );
    assert_eq!(
        refused(|v| put(v, "/reward/fall", "weight", json!(-1.0))),
        "reward.fall.weight"
    );
}

// AC: MP-10.1
#[test]
fn a_hash_must_be_64_lower_case_hex_digits() {
    let upper = "0DFBCB206668C9BD42DD24627D925D9E38974F1AEC93BAFE152D06296635ADFE";
    assert_eq!(
        refused(|v| put(v, "", "body_sha256", json!(upper))),
        "body_sha256"
    );
    assert_eq!(
        refused(|v| put(v, "", "clip_sha256", json!("abc"))),
        "clip_sha256"
    );
    let long = "a".repeat(65);
    assert_eq!(
        refused(|v| put(v, "", "clip_sha256", json!(long))),
        "clip_sha256"
    );
}

// AC: MP-10.1
#[test]
fn the_ground_is_a_whole_number_of_cells() {
    assert_eq!(
        refused(|v| put(v, "", "ground_size", json!(48.1))),
        "ground_size"
    );
    assert_eq!(
        refused(|v| put(v, "", "ground_size", json!(0))),
        "ground_size"
    );
    let mut ok = settings_json();
    put(&mut ok, "", "ground_size", json!(48.25));
    Settings::from_json(&ok.to_string()).expect("a whole number of cells");
}

// AC: MP-10.1
#[test]
fn a_request_has_the_settings_and_the_level() {
    let request = Request::from_json(&request_json(&settings_json())).expect("a request");
    assert_eq!(request.level, 3);
    assert_eq!(request.settings, committed());
}

// AC: MP-10.1
#[test]
fn a_request_is_refused_by_name() {
    let refuse = |text: String| key_of(Request::from_json(&text).expect_err("refused"));
    let plain = settings_json().to_string();
    assert_eq!(refuse(plain), "curriculum");
    let with = |level: u64, levels: u64| {
        let mut value = settings_json();
        value["curriculum"] = json!({"level": level, "levels": levels});
        value.to_string()
    };
    assert_eq!(refuse(with(0, 12)), "curriculum.level");
    assert_eq!(refuse(with(13, 12)), "curriculum.level");
    assert_eq!(refuse(with(1, 11)), "curriculum.levels");
    let mut unknown = settings_json();
    unknown["curriculum"] = json!({"level": 1, "levels": 12, "x": 1});
    assert_eq!(refuse(unknown.to_string()), "curriculum.x");
    let mut stray = settings_json();
    put(&mut stray, "/lost", "anlge", json!(1.0));
    assert_eq!(refuse(request_json(&stray)), "lost.anlge");
    assert_eq!(Request::from_json(&with(12, 12)).expect("last").level, 12);
}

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
