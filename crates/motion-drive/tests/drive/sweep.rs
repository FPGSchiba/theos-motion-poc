//! A whole sweep on a small plan: its values and its recordings. Every clip and scene is synthetic.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::LazyLock;

use motion_drive::Stage;
use motion_drive::episode::{self, Setup};
use motion_drive::sweep::{Outcome, Plan, Setting};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::EpisodeReader;
use motion_formats::results::{self, Machine, Measure, Physics, Question, Results};
use motion_formats::scene::Scene;
use motion_formats::{FormatName, FormatVersion};
use motion_metrics::{Episode, Input, StrikeMode, Totals};
use motion_sim::settings::standard;

use crate::sweeps::{
    COMMIT, Files, of_scene, plan, punching, scene_file, scenes, small, text, value, walking,
    without_help,
};

const FIXED: [&str; 4] = ["flat", "bumps", "shoves", "punch"];

/// A sweep that ran, with its recordings in `runs` below its files.
struct Ran {
    files: Files,
    outcome: Outcome,
}

fn ran(plan: Plan) -> Ran {
    let files = Files::holding(&scenes());
    let sweep = files.prepare(plan).expect("a sweep");
    let outcome = sweep.run(Some(&files.root().join("runs")));
    Ran {
        outcome: outcome.expect("an outcome"),
        files,
    }
}

static SMALL: LazyLock<Ran> = LazyLock::new(|| ran(small()));
/// No help at all, two settings on one grid scene, and punches that start after the doll fell.
static HELPLESS: LazyLock<Ran> = LazyLock::new(|| ran(helpless()));

fn helpless() -> Plan {
    let others = ["bumps", "shoves"];
    without_help(plan(&["flat"], &others, 158, 3, &[0.0]))
}

fn with_scene(setting: &Setting, scene: Option<&str>) -> Conditions {
    let scene = scene.map(|s| ("scene".to_owned(), ConditionValue::Text(s.to_owned())));
    let all: BTreeMap<_, _> = setting.conditions().into_iter().chain(scene).collect();
    Conditions::new(all)
}

fn without_part(measure: &Measure) -> Conditions {
    let all = measure.conditions.iter().flat_map(Conditions::iter);
    let rest = all.filter(|(name, _)| *name != "part");
    Conditions::new(rest.map(|(n, v)| (n.clone(), v.clone())).collect())
}

/// The values of one setting over the grid scenes.
fn of_setting(outcome: &Outcome, setting: &Setting) -> Vec<Measure> {
    let wanted = with_scene(setting, None);
    let is_of = |m: &&Measure| without_part(m) == wanted;
    outcome.values.iter().filter(is_of).cloned().collect()
}

/// The totals of the scene called `name` at `setting`, run and measured here.
fn measured(files: &Files, name: &str, setting: &Setting) -> Totals {
    let path = files.root().join(scene_file(name));
    let mut stage = Stage::load(&path, files.root(), &files.data()).expect("a stage");
    let helper = stage.scene.helper.as_ref().expect("a helper");
    stage.scene.helper = Some(setting.helper(helper));
    let setup = Setup {
        settings: &standard(),
        commit: COMMIT,
        conditions: None,
    };
    let played = episode::run(&stage, &setup, None).expect("an episode");
    let input = Input {
        episode: &played.episode,
        strikes: StrikeMode::Search,
        reference: played.reference.as_ref(),
    };
    Totals::of(&input).expect("totals")
}

fn results(outcome: &Outcome) -> Results {
    Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question: Some(Question::R1),
        command: "motion sweep".to_owned(),
        commit: COMMIT.to_owned(),
        dirty: false,
        machine: Machine {
            os: "synthetic".to_owned(),
            arch: "synthetic".to_owned(),
            cpu: "synthetic".to_owned(),
            cores: 1,
        },
        physics: Physics::Rapier(standard()),
        seeds: outcome.seeds.clone(),
        values: outcome.values.clone(),
    }
}

// AC: MP-08.4
#[test]
fn every_setting_has_the_values_of_the_grid_scenes_together() {
    let Ran { files, outcome } = &*SMALL;
    for setting in small().grid.settings() {
        let totals = measured(files, "flat", &setting) + measured(files, "bumps", &setting);
        let wanted = totals.measures(&with_scene(&setting, None));
        let got = of_setting(outcome, &setting);
        assert_eq!(got, wanted.expect("values"), "{setting:?}");
        for name in [
            "joint_error",
            "pelvis_drift",
            "helper_share",
            "helper_side_share",
        ] {
            assert!(value(&got, name).is_some(), "`{name}` at {setting:?}");
        }
        assert_eq!(value(&got, "episodes"), Some(2.0));
    }
}

// AC: MP-08.4
#[test]
fn every_fixed_scene_has_its_values_at_the_best_setting() {
    let Ran { files, outcome } = &*SMALL;
    for name in FIXED {
        let totals = measured(files, name, &outcome.best);
        let wanted = totals.measures(&with_scene(&outcome.best, Some(name)));
        assert_eq!(of_scene(outcome, name), wanted.expect("values"), "{name}");
    }
}

// AC: MP-08.4
#[test]
fn the_punches_have_their_values_and_the_peak_of_the_clip() {
    let outcome = &SMALL.outcome;
    let values = of_scene(outcome, "punch-starts");
    let conditions = with_scene(&outcome.best, Some("punch-starts"));
    assert!(values.iter().all(|m| without_part(m) == conditions));
    assert_eq!(value(&values, "episodes"), Some(3.0));
    assert_eq!(value(&values, "attempts"), Some(3.0));
    // Every step is compared with the clips.
    let time = value(&values, "measured_time").expect("a time");
    assert_eq!(value(&values, "compared_time"), Some(time));
    for (name, unit) in [
        ("clip_peak_limb_speed", "m/s"),
        ("peak_limb_speed_share", "%"),
    ] {
        let found: Vec<&Measure> = values.iter().filter(|m| m.name == name).collect();
        assert_eq!(found.len(), 1, "`{name}`");
        assert_eq!(found[0].unit, unit);
        assert_eq!(
            text(found[0].conditions.as_ref(), "part"),
            Some("right_hand")
        );
    }
    assert_eq!(outcome.reports.len(), 3);
}

// AC: MP-08.4
#[test]
fn the_best_setting_is_the_one_that_holds_the_doll_up() {
    let outcome = &SMALL.outcome;
    assert_eq!(outcome.best, small().grid.settings()[1]);
    assert_eq!(outcome.usable, 1);
    let alone: Vec<&Measure> = outcome
        .values
        .iter()
        .filter(|m| m.conditions.is_none())
        .collect();
    let share = value(&of_setting(outcome, &outcome.best), "helper_share").expect("a share");
    let got: Vec<_> = alone
        .iter()
        .map(|m| (m.name.as_str(), m.value, m.unit.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("usable_settings", 1.0, "count"),
            ("best_helper_share", share, "%")
        ]
    );
}

// AC: MP-08.4
#[test]
fn the_values_make_a_valid_results_file() {
    for outcome in [&SMALL.outcome, &HELPLESS.outcome] {
        results::validate(&results(outcome)).expect("valid results");
        // Nothing but the settings, the four scenes, the punches and the two numbers of the grid.
        let known = |m: &Measure| match text(m.conditions.as_ref(), "scene") {
            Some(scene) => FIXED.contains(&scene) || scene == "punch-starts",
            None => true,
        };
        assert!(outcome.values.iter().all(known));
        assert_eq!(outcome.seeds, [0, 3, 5]);
    }
}

// AC: MP-08.4
#[test]
fn the_number_of_threads_changes_nothing() {
    for threads in [1, 4] {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build();
        let again = pool.expect("a pool").install(|| ran(small()));
        assert_eq!(again.outcome.values, SMALL.outcome.values, "{threads}");
        assert_eq!(again.outcome.reports, SMALL.outcome.reports, "{threads}");
        assert_eq!(again.outcome.seeds, SMALL.outcome.seeds);
        for name in FIXED {
            let bytes = |ran: &Ran| std::fs::read(recording(&ran.files, name)).expect("a file");
            assert!(bytes(&again) == bytes(&SMALL), "`{name}`, {threads}");
        }
    }
}

// AC: MP-08.4
#[test]
fn without_a_usable_setting_the_rest_is_still_there() {
    let outcome = &HELPLESS.outcome;
    assert_eq!(outcome.usable, 0);
    let alone = |name: &str| {
        let found = outcome.values.iter().find(|m| m.name == name);
        found.map(|m| (m.value, m.conditions.is_none()))
    };
    assert_eq!(alone("usable_settings"), Some((0.0, true)));
    assert_eq!(alone("best_helper_share"), None);
    let settings = helpless().grid.settings();
    assert_eq!(settings.len(), 2);
    let time = |s: &Setting| value(&of_setting(outcome, s), "measured_time").expect("a time");
    let longest = settings.iter().map(time).fold(0.0, f64::max);
    for setting in &settings {
        let totals = measured(&HELPLESS.files, "flat", setting);
        let wanted = totals.measures(&with_scene(setting, None));
        assert_eq!(of_setting(outcome, setting), wanted.expect("values"));
    }
    assert!((time(&outcome.best) - longest).abs() < f64::EPSILON);
    for name in FIXED {
        let episodes = value(&of_scene(outcome, name), "episodes");
        assert_eq!(episodes, Some(1.0), "{name}");
    }
}

// AC: MP-08.4
#[test]
fn when_every_punch_misses_there_is_no_share_of_the_peak() {
    let outcome = &HELPLESS.outcome;
    let values = of_scene(outcome, "punch-starts");
    assert_eq!(value(&values, "missed_attempts"), Some(3.0));
    assert_eq!(value(&values, "peak_limb_speed_share"), None);
    assert!(value(&values, "clip_peak_limb_speed").is_some());
    assert_eq!(outcome.reports.len(), 3);
}

fn recording(files: &Files, name: &str) -> std::path::PathBuf {
    files.root().join(format!("runs/{name}.episode.msgpack"))
}

fn names_in(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).expect("a folder");
    let mut names: Vec<String> = entries
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .into_string()
                .expect("text")
        })
        .collect();
    names.sort();
    names
}

// AC: MP-08.4
#[test]
fn the_recordings_are_the_fixed_scenes_at_the_best_setting() {
    let Ran { files, outcome } = &*SMALL;
    let sweep = files.prepare(small()).expect("a sweep");
    let mut names = sweep.recording_names();
    assert_eq!(names, FIXED.map(|n| format!("{n}.episode.msgpack")));
    names.sort();
    assert_eq!(names_in(&files.root().join("runs")), names);
    let reports: Vec<&String> = outcome.reports.iter().map(|(name, _)| name).collect();
    assert_eq!(sweep.report_names().iter().collect::<Vec<_>>(), reports);
    for scene in scenes() {
        let file = File::open(recording(files, &scene.name)).expect("a recording");
        let reader = EpisodeReader::new(BufReader::new(file)).expect("a header");
        let episode = Episode::read(reader).expect("a whole episode");
        let header = episode.header();
        assert_eq!(header.conditions, Some(with_scene(&outcome.best, None)));
        assert_eq!(header.commit, COMMIT);
        let helper = scene.helper.map(|helper| outcome.best.helper(&helper));
        assert_eq!(header.scene, Scene { helper, ..scene });
    }
}

#[test]
fn without_a_folder_nothing_is_recorded() {
    let files = Files::holding(&[walking("flat", 5, 2), punching()]);
    let before = names_in(files.root());
    let sweep = files.prepare(plan(&["flat"], &[], 60, 1, &[500.0]));
    sweep.expect("a sweep").run(None).expect("an outcome");
    assert_eq!(names_in(files.root()), before);
}
