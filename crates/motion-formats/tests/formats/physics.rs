//! The physics settings (§6.8): the example's settings are valid, each rejection names its path,
//! `differences` names the keys that changed, and the JSON text of a policy round-trips.

use motion_formats::FormatError;
use motion_formats::physics::{JointKind, PhysicsSettings};
use motion_formats::results::{self, Physics};

use crate::support::{example, parse_path, paths};

/// The settings of the results example.
pub fn example_settings() -> PhysicsSettings {
    match results::load(&example("sweep.results.json"))
        .expect("the example loads")
        .physics
    {
        Physics::Rapier(settings) => settings,
        Physics::NotUsed { .. } => panic!("the example uses Rapier"),
    }
}

/// The paths of the problems of the example settings after `edit`.
fn after(edit: impl FnOnce(&mut PhysicsSettings)) -> Vec<String> {
    let mut settings = example_settings();
    edit(&mut settings);
    paths(settings.validate())
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_example_settings_are_valid_and_have_the_documented_values() {
    let settings = example_settings();
    assert_eq!(settings.validate().map_err(|e| e.to_string()), Ok(()));
    assert_eq!(settings.rapier_version, "0.36.1");
    assert_eq!(settings.features, ["dim3", "f32", "std"]);
    assert_eq!(settings.steps_per_second, 60);
    assert_eq!(settings.joints, JointKind::Impulse);
    assert_eq!(settings.solver_iterations, 8);
    assert!((settings.dt() - 1.0 / 60.0).abs() < 1e-9);
}

// AC: MP-01.7, MP-01.8
#[test]
fn no_steps_per_second_no_solver_iterations_and_no_version_are_rejected() {
    assert_eq!(after(|s| s.steps_per_second = 0), ["steps_per_second"]);
    assert_eq!(after(|s| s.solver_iterations = 0), ["solver_iterations"]);
    assert_eq!(
        after(|s| s.rapier_version = String::new()),
        ["rapier_version"]
    );
    assert_eq!(
        after(|s| {
            s.steps_per_second = 0;
            s.solver_iterations = 0;
            s.rapier_version = String::new();
        }),
        ["rapier_version", "steps_per_second", "solver_iterations"]
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn features_must_be_sorted_unique_and_not_empty() {
    let features = |list: &[&str]| list.iter().map(|f| (*f).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        after(|s| s.features = features(&["f32", "dim3"])),
        ["features[1]"]
    );
    assert_eq!(
        after(|s| s.features = features(&["dim3", "dim3", "f32"])),
        ["features[1]"]
    );
    assert_eq!(
        after(|s| s.features = features(&["", "dim3"])),
        ["features[0]"]
    );
    assert_eq!(after(|s| s.features = Vec::new()), Vec::<String>::new());
}

// AC: MP-01.7, MP-01.8
#[test]
fn gravity_must_be_finite() {
    assert_eq!(after(|s| s.gravity[1] = f32::NAN), ["gravity"]);
    assert_eq!(after(|s| s.gravity[0] = f32::INFINITY), ["gravity"]);
    assert_eq!(after(|s| s.gravity = [0.0; 3]), Vec::<String>::new());
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_validator_describes_what_ran_and_does_not_require_the_values_of_g1() {
    let other = after(|s| {
        s.steps_per_second = 120;
        s.solver_iterations = 4;
        s.joints = JointKind::Multibody;
        s.internal_pgs_iterations = 0;
        s.stabilization_iterations = 0;
        s.warmstart_joints = false;
        s.max_ccd_substeps = 0;
    });
    assert_eq!(other, Vec::<String>::new());
}

// AC: MP-01.7
#[test]
fn a_time_step_is_one_over_the_steps_per_second() {
    let mut settings = example_settings();
    settings.steps_per_second = 120;
    assert!((settings.dt() - 1.0 / 120.0).abs() < 1e-9);
}

// AC: MP-01.7
#[test]
fn equal_settings_differ_in_no_key() {
    assert_eq!(
        example_settings().differences(&example_settings()),
        Vec::<&str>::new()
    );
}

// AC: MP-01.7
#[test]
fn several_changed_keys_are_listed_in_file_order() {
    let mut other = example_settings();
    other.max_ccd_substeps = 4;
    other.rapier_version = "0.99.0".to_owned();
    other.gravity = [0.0, -1.62, 0.0];
    assert_eq!(
        example_settings().differences(&other),
        ["rapier_version", "gravity", "max_ccd_substeps"]
    );
}

/// One test per key: changing only that key makes `differences` name exactly that key.
macro_rules! differs_in {
    ($test:ident, $key:literal, $edit:expr) => {
        // AC: MP-01.7
        #[test]
        fn $test() {
            let mut other = example_settings();
            let edit: fn(&mut PhysicsSettings) = $edit;
            edit(&mut other);
            assert_eq!(example_settings().differences(&other), [$key]);
            assert_eq!(other.differences(&example_settings()), [$key]);
        }
    };
}

differs_in!(rapier_version_differs, "rapier_version", |s| {
    s.rapier_version = "0.99.0".to_owned();
});
differs_in!(features_differ, "features", |s| s
    .features
    .push("zzz".to_owned()));
differs_in!(steps_per_second_differs, "steps_per_second", |s| {
    s.steps_per_second = 120;
});
differs_in!(gravity_differs, "gravity", |s| s.gravity[2] = 0.5);
differs_in!(joints_differ, "joints", |s| s.joints = JointKind::Multibody);
differs_in!(solver_iterations_differ, "solver_iterations", |s| {
    s.solver_iterations = 4;
});
differs_in!(
    internal_pgs_iterations_differ,
    "internal_pgs_iterations",
    |s| {
        s.internal_pgs_iterations = 2;
    }
);
differs_in!(
    stabilization_iterations_differ,
    "stabilization_iterations",
    |s| {
        s.stabilization_iterations = 2;
    }
);
differs_in!(warmstart_joints_differs, "warmstart_joints", |s| {
    s.warmstart_joints = false;
});
differs_in!(max_ccd_substeps_differs, "max_ccd_substeps", |s| {
    s.max_ccd_substeps = 2;
});

// AC: MP-01.7
#[test]
fn the_json_text_round_trips_and_is_a_value_of_its_own() {
    let settings = example_settings();
    let text = settings.to_json().expect("valid settings write");
    assert!(
        !text.contains("\"format\"") && !text.contains("\"version\""),
        "{text}"
    );
    assert!(
        !text.contains('\n'),
        "one line, so that it can be stored and compared as text"
    );
    assert_eq!(
        PhysicsSettings::from_json(&text).expect("it reads back"),
        settings
    );
    assert_eq!(
        settings.to_json().expect("again"),
        text,
        "the text is stable"
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_json_text_refuses_an_unknown_key_and_text_after_the_value() {
    let text = example_settings().to_json().expect("valid settings write");
    let with_key = text.replacen('{', "{\"extra\":1,", 1);
    assert_eq!(
        parse_path(PhysicsSettings::from_json(&with_key).map(|_| ())),
        "extra"
    );
    let with_tail = format!("{text} {{}}");
    assert!(matches!(
        PhysicsSettings::from_json(&with_tail),
        Err(FormatError::Parse { .. })
    ));
    assert!(matches!(
        PhysicsSettings::from_json(&text.replacen("\"joints\":\"Impulse\",", "", 1)),
        Err(FormatError::Parse { .. })
    ));
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_json_text_is_validated_when_read_and_when_written() {
    let text = example_settings().to_json().expect("valid settings write");
    let zero = text.replacen("\"steps_per_second\":60", "\"steps_per_second\":0", 1);
    assert_eq!(
        paths(PhysicsSettings::from_json(&zero).map(|_| ())),
        ["steps_per_second"]
    );
    let mut bad = example_settings();
    bad.gravity[0] = f32::NAN;
    assert_eq!(paths(bad.to_json().map(|_| ())), ["gravity"]);
}

// AC: MP-01.4, MP-01.7
#[test]
fn the_settings_survive_messagepack_in_both_layouts() {
    let settings = example_settings();
    let as_arrays = rmp_serde::to_vec(&settings).expect("written");
    let as_maps = rmp_serde::to_vec_named(&settings).expect("written");
    for bytes in [as_arrays, as_maps] {
        let back: PhysicsSettings = rmp_serde::from_slice(&bytes).expect("read back");
        assert_eq!(back, settings);
    }
}
