//! The settings of the strike task: the committed config, and what they refuse.

use motion_tasks::strike::settings::{BOX, Level, NOTICE, PAUSE, Request, Settings};
use motion_tasks::{StepRange, TaskError};
use serde_json::{Value, json};

use crate::imitation_settings::key_of;
use crate::synthetic::root;

const CONFIG: &str = include_str!("../../../../configs/strike.toml");
const IMITATION: &str = include_str!("../../../../configs/imitation.toml");

/// A whole training config as JSON.
fn whole(config: &str) -> Value {
    let table: toml::Table = config.parse().expect("the config parses");
    serde_json::to_value(table).expect("toml to json")
}

/// The `[env.args.settings]` table of the committed config, as JSON.
fn settings_json() -> Value {
    whole(CONFIG)["env"]["args"]["settings"].take()
}

pub(crate) fn committed() -> Settings {
    Settings::from_training_config(CONFIG).expect("the config is valid")
}

/// The keys of the table at `pointer`.
fn table<'a>(value: &'a mut Value, pointer: &str) -> &'a mut serde_json::Map<String, Value> {
    let found = value.pointer_mut(pointer).expect("the key is there");
    found.as_object_mut().expect("an object")
}

/// The key the settings are refused at, after `edit`.
fn refused(edit: impl FnOnce(&mut Value)) -> String {
    let mut value = settings_json();
    edit(&mut value);
    key_of(Settings::from_json(&value.to_string()).expect_err("must be refused"))
}

/// The key the settings are refused at with `key` of the table at `pointer` set to `to`.
fn with(pointer: &str, key: &str, to: Value) -> String {
    refused(|v| drop(table(v, pointer).insert(key.to_owned(), to)))
}

/// The key the settings are refused at without `key` of the table at `pointer`.
fn without(pointer: &str, key: &str) -> String {
    refused(|v| drop(table(v, pointer).remove(key).expect("the key was there")))
}

// AC: MP-12.1
#[test]
fn the_config_has_the_values_of_the_spec_and_reads_both_ways() {
    let settings = committed();
    let from_json = Settings::from_json(&settings_json().to_string()).expect("json");
    assert_eq!(settings, from_json);
    assert_eq!(settings.punch, "clips/cross_right.clip.json");
    let strike = &settings.strike;
    assert_eq!(strike.part, "right_hand");
    assert_eq!((strike.hold_frame, strike.peak_frame), (32, 37));
    assert_eq!(strike.notice_steps, StepRange::new(7, 36));
    assert_eq!(strike.pause_steps, StepRange::new(75, 150));
    assert_eq!(json!(strike.r#box), json!([0.30, 0.25, 0.15]));
    let levels = [1.0, 0.6, 0.3, 0.2].map(|helper_factor| Level { helper_factor });
    assert_eq!(settings.levels, levels);
    let term = |name: &str| {
        let term = settings.reward.get(name).expect(name);
        json!([term.weight, term.sigma])
    };
    assert_eq!(term("strike_position"), json!([20.0, 0.2]));
    assert_eq!(term("strike_speed"), json!([10.0, 1.5]));
    assert_eq!(settings.reward.len(), 16);
    assert_eq!(settings.episode_steps(60).expect("whole steps"), 1200);
}

// AC: MP-12.1
#[test]
fn the_constants_are_those_of_the_spec() {
    let strike = committed().strike;
    assert_eq!(strike.notice_steps, NOTICE);
    assert_eq!(strike.pause_steps, PAUSE);
    assert_eq!(json!(strike.r#box), json!(BOX));
}

// AC: MP-12.1
#[test]
fn every_shared_key_has_the_value_of_the_imitation_config() {
    let mut strike = whole(CONFIG);
    let mut imitation = whole(IMITATION);
    assert_eq!(strike["name"], "strike");
    assert_eq!(strike["env"]["args"]["task"], "strike");
    assert_eq!(strike["curriculum"], json!({"levels": 4, "success": 0.9}));
    // What is left after this is shared: the helper, the lost limits and the 14 terms included.
    for (pointer, keys) in [
        ("", &["name", "curriculum"][..]),
        ("/env/args", &["task"]),
        ("/env/args/settings", &["levels"]),
        ("/train", &["iterations"]),
    ] {
        for key in keys {
            table(&mut strike, pointer).remove(*key).expect("a key");
            table(&mut imitation, pointer).remove(*key).expect("a key");
        }
    }
    for key in ["punch", "punch_sha256", "strike"] {
        let settings = table(&mut strike, "/env/args/settings");
        settings.remove(key).expect("a key of the strike");
    }
    for key in ["strike_position", "strike_speed"] {
        let reward = table(&mut strike, "/env/args/settings/reward");
        reward.remove(key).expect("a term of the strike");
    }
    let settings = table(&mut imitation, "/env/args/settings");
    settings.remove("shove_interval").expect("its own key");
    assert_eq!(strike, imitation);
}

// AC: MP-12.1
#[test]
fn the_hashes_of_the_clips_are_those_of_the_licence_list() {
    let settings = committed();
    let licences = std::fs::read_to_string(root().join("data/LICENSES.md")).expect("the list");
    for (file, hash) in [
        (&settings.clip, &settings.clip_sha256),
        (&settings.punch, &settings.punch_sha256),
    ] {
        let line = licences.lines().find(|l| l.contains(&format!("`{file}`")));
        let line = line.expect("the licence list has the clip");
        assert!(line.contains(hash.as_str()), "{line}");
    }
}

// AC: MP-12.1
#[test]
fn an_unknown_key_is_named_at_every_depth() {
    assert_eq!(with("", "punchh", json!("x")), "punchh");
    assert_eq!(
        with("", "shove_interval", json!([3.0, 8.0])),
        "shove_interval"
    );
    assert_eq!(with("/strike", "parts", json!("x")), "strike.parts");
    assert_eq!(with("/lost", "anlge", json!(1.0)), "lost.anlge");
    assert_eq!(with("/helper", "damping2", json!(1.0)), "helper.damping2");
    assert_eq!(
        with("/reward/strike_speed", "extra", json!(1)),
        "reward.strike_speed.extra"
    );
    assert_eq!(
        with("/levels/0", "ground_height", json!([0.0, 0.0])),
        "levels[0].ground_height"
    );
}

// AC: MP-12.1
#[test]
fn a_missing_key_is_named_at_every_depth() {
    for key in ["clip", "punch", "punch_sha256", "strike", "levels"] {
        assert_eq!(without("", key), key);
    }
    for key in [
        "part",
        "hold_frame",
        "peak_frame",
        "notice_steps",
        "pause_steps",
        "box",
    ] {
        assert_eq!(without("/strike", key), format!("strike.{key}"));
    }
    assert_eq!(without("/lost", "angle"), "lost.angle");
    assert_eq!(without("/helper", "damping"), "helper.damping");
    assert_eq!(
        without("/reward/strike_speed", "weight"),
        "reward.strike_speed.weight"
    );
    assert_eq!(
        without("/levels/2", "helper_factor"),
        "levels[2].helper_factor"
    );
}

// AC: MP-12.1
#[test]
fn the_reward_has_the_shared_terms_and_the_two_of_the_strike() {
    for term in ["fall", "root_position", "strike_position", "strike_speed"] {
        assert_eq!(without("/reward", term), format!("reward.{term}"));
    }
    for term in ["jump", "strike_height"] {
        assert_eq!(
            with("/reward", term, json!({"weight": 1.0})),
            format!("reward.{term}")
        );
    }
    for term in ["strike_position", "strike_speed"] {
        let table = format!("/reward/{term}");
        assert_eq!(without(&table, "sigma"), format!("reward.{term}.sigma"));
        assert_eq!(
            with(&table, "sigma", json!(0.0)),
            format!("reward.{term}.sigma")
        );
        assert_eq!(
            with(&table, "weight", json!(-1.0)),
            format!("reward.{term}.weight")
        );
    }
    assert_eq!(
        with("/reward/fall", "sigma", json!(1.0)),
        "reward.fall.sigma"
    );
}

// AC: MP-12.1
#[test]
fn notice_and_pause_stay_within_their_limits() {
    for range in [[6, 36], [7, 37], [20, 10]] {
        assert_eq!(
            with("/strike", "notice_steps", json!(range)),
            "strike.notice_steps"
        );
    }
    for range in [[62, 150], [75, 151], [100, 90]] {
        assert_eq!(
            with("/strike", "pause_steps", json!(range)),
            "strike.pause_steps"
        );
    }
    let mut narrow = settings_json();
    let strike = table(&mut narrow, "/strike");
    strike.insert("notice_steps".to_owned(), json!([10, 10]));
    strike.insert("pause_steps".to_owned(), json!([63, 150]));
    Settings::from_json(&narrow.to_string()).expect("a part of the limits");
}

// AC: MP-12.1
#[test]
fn the_box_is_at_most_that_of_the_spec() {
    for sides in [
        [0.31, 0.25, 0.15],
        [0.30, 0.26, 0.15],
        [0.30, 0.25, 0.16],
        [-0.1, 0.25, 0.15],
    ] {
        assert_eq!(with("/strike", "box", json!(sides)), "strike.box");
    }
    // JSON has no such number, but TOML has.
    let config = CONFIG.replace("box = [0.30, 0.25, 0.15]", "box = [0.30, nan, 0.15]");
    assert_ne!(config, CONFIG);
    let error = Settings::from_training_config(&config).expect_err("must be refused");
    assert_eq!(key_of(error), "strike.box");
    let mut point = settings_json();
    table(&mut point, "/strike").insert("box".to_owned(), json!([0.0, 0.0, 0.0]));
    Settings::from_json(&point.to_string()).expect("a target that never moves");
}

// AC: MP-12.1
#[test]
fn the_peak_comes_after_the_hold() {
    for frame in [32, 31, 0] {
        assert_eq!(
            with("/strike", "peak_frame", json!(frame)),
            "strike.peak_frame"
        );
    }
}

// AC: MP-12.1
#[test]
fn the_clip_moves_only_after_the_shortest_notice() {
    let frames = |peak: u32, shortest: u32| {
        let mut value = settings_json();
        let strike = table(&mut value, "/strike");
        strike.insert("peak_frame".to_owned(), json!(peak));
        strike.insert("notice_steps".to_owned(), json!([shortest, 36]));
        Settings::from_json(&value.to_string()).map_err(Box::new)
    };
    // The hold ends at frame 32.
    frames(38, 7).expect("the clip moves 6 steps before the strike");
    let error = frames(39, 7).expect_err("it moves as the strike is told");
    assert_eq!(key_of(*error), "strike.peak_frame");
    frames(39, 8).expect("told a step earlier");
}

// AC: MP-12.1
#[test]
fn the_factors_start_at_1_and_never_rise() {
    let levels = |factors: &[f64]| {
        let list: Vec<Value> = factors
            .iter()
            .map(|f| json!({"helper_factor": f}))
            .collect();
        with("", "levels", json!(list))
    };
    assert_eq!(levels(&[]), "levels");
    assert_eq!(levels(&[0.9, 0.5]), "levels[0].helper_factor");
    assert_eq!(levels(&[1.0, 0.5, 0.6]), "levels[2].helper_factor");
    assert_eq!(levels(&[1.0, 1.1]), "levels[1].helper_factor");
    assert_eq!(levels(&[1.0, 0.5, -0.1]), "levels[2].helper_factor");
}

// AC: MP-12.1
#[test]
fn numbers_beyond_their_limits_are_refused_by_name() {
    for (key, to) in [
        ("friction", json!([0.3, 1.0])),
        ("mass_scale", json!([0.9, 1.2])),
        ("motor_scale", json!([0.8, 1.1])),
        ("delay_steps", json!([0, 3])),
        ("episode_seconds", json!(0)),
        ("ground_size", json!(48.1)),
        ("body_sha256", json!("abc")),
        ("clip_sha256", json!("abc")),
        ("punch_sha256", json!("abc")),
    ] {
        assert_eq!(with("", key, to), key);
    }
    assert_eq!(with("/lost", "angle", json!(0)), "lost.angle");
    assert_eq!(
        with("/helper", "max_up_force", json!(-1.0)),
        "helper.max_up_force"
    );
}

/// Reads the committed settings with `curriculum`.
fn request(curriculum: Value) -> Result<Request, Box<TaskError>> {
    let mut value = settings_json();
    table(&mut value, "").insert("curriculum".to_owned(), curriculum);
    Request::from_json(&value.to_string()).map_err(Box::new)
}

// AC: MP-12.1
#[test]
fn a_request_has_the_settings_and_the_level() {
    let found = request(json!({"level": 4, "levels": 4})).expect("a request");
    assert_eq!(found.level, 4);
    assert_eq!(found.settings, committed());
}

// AC: MP-12.1
#[test]
fn a_wrong_curriculum_is_refused_by_name() {
    let refuse = |curriculum| key_of(*request(curriculum).expect_err("refused"));
    assert_eq!(refuse(json!({"level": 0, "levels": 4})), "curriculum.level");
    assert_eq!(refuse(json!({"level": 5, "levels": 4})), "curriculum.level");
    assert_eq!(
        refuse(json!({"level": 1, "levels": 12})),
        "curriculum.levels"
    );
    assert_eq!(
        refuse(json!({"level": 1, "levels": 4, "x": 1})),
        "curriculum.x"
    );
    let plain = Request::from_json(&settings_json().to_string()).expect_err("refused");
    assert_eq!(key_of(plain), "curriculum");
}
