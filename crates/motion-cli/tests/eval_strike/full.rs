//! What a whole evaluation must have written: the results file, the recordings, and that both say
//! the same.

use std::collections::BTreeSet;
use std::fs;
use std::io::BufReader;

use motion_drive::{Driver, episode};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{EpisodeReader, Header};
use motion_formats::results::{Measure, Results};
use motion_formats::scene::Scene;
use motion_metrics::{Aim, Aimed, Episode, Input, StrikeMode, Totals, aim_counts, aim_measures};
use motion_sim::settings::standard;
use motion_tasks::strike::schedule::placed;
use motion_tasks::strike::{Generated, generated};

use crate::repo::{Repo, bits, group, number, single, text};
use crate::{ResultOf, TestResult};

/// What P07 computes over the 100 episodes of a controller, with the part, in its order. A value that
/// may be missing is not here.
const MEASURED: [(&str, Option<&str>); 17] = [
    ("episodes", None),
    ("broken_episodes", None),
    ("falls", None),
    ("measured_time", None),
    ("falls_per_minute", None),
    ("helper_share", None),
    ("helper_side_share", None),
    ("footsteps", None),
    ("compared_time", None),
    ("joint_error", None),
    ("pelvis_drift", None),
    ("strikes", Some("left_hand")),
    ("attempts", Some("left_hand")),
    ("missed_attempts", Some("left_hand")),
    ("strikes", Some("right_hand")),
    ("attempts", Some("right_hand")),
    ("missed_attempts", Some("right_hand")),
];

/// The values of R4 that are always there, and the counts of a band.
const AIMED: [&str; 4] = [
    "strikes_due",
    "strikes_on_target",
    "strikes_on_time",
    "strikes_past_target",
];

/// The single values at the end of the file.
const SINGLE: [&str; 6] = [
    "level",
    "helper_factor",
    "level_passed",
    "train_steps_per_second",
    "train_collect_steps_per_second",
    "train_env_steps",
];

/// Checks `results` and the recordings in `runs/rec`, both of the fixture's run in `repo`.
pub fn check(results: &Results, repo: &Repo) -> TestResult {
    assert_order(results);
    for controller in ["policy", "no_learning"] {
        assert_values_of(results, controller);
        assert_bands(results, controller);
    }
    // The level leaves the whole helper, which is the best setting of R1, so what tells the two apart
    // is the policy alone.
    let all = |controller| bits(group(results, controller, None));
    assert_ne!(all("policy"), all("no_learning"));
    assert_single_values(results);
    assert_recordings(results, repo)
}

/// The values of the policy, those of the doll without learning, then those of the checkpoint; within a
/// controller those of all strikes, then the bands.
fn assert_order(results: &Results) {
    let mut found: Vec<(Option<&str>, Option<&str>)> = results
        .values
        .iter()
        .map(|m| (text(m, "controller"), text(m, "notice")))
        .collect();
    found.dedup();
    let bands = [None, Some("7-12"), Some("13-24"), Some("25-36")];
    let mut expected = Vec::new();
    for controller in ["policy", "no_learning"] {
        expected.extend(bands.map(|band| (Some(controller), band)));
    }
    expected.push((None, None));
    assert_eq!(found, expected);
}

/// A controller has every value over 100 strikes, with no condition but the controller and the part.
fn assert_values_of(results: &Results, controller: &str) {
    let values = group(results, controller, None);
    for measure in &values {
        let conditions = measure.conditions.iter().flat_map(|c| c.iter());
        let names: BTreeSet<&str> = conditions.map(|(name, _)| name.as_str()).collect();
        let mut expected = BTreeSet::from(["controller"]);
        expected.extend(text(measure, "part").map(|_| "part"));
        assert_eq!(names, expected, "{}", measure.name);
    }
    let of = |name: &str, part: Option<&str>| {
        let found = values
            .iter()
            .find(|m| m.name == name && text(m, "part") == part);
        found.unwrap_or_else(|| panic!("{controller} has no {name} of {part:?}"))
    };
    for (name, part) in MEASURED {
        of(name, part);
    }
    for name in AIMED {
        of(name, None);
    }
    for (name, part, count) in [
        ("episodes", None, 100.0),
        ("strikes_due", None, 100.0),
        ("attempts", Some("right_hand"), 100.0),
        ("attempts", Some("left_hand"), 0.0),
    ] {
        assert!((of(name, part).value - count).abs() < 1e-12, "{name}");
    }
    // The fixture's doll gets to some due steps and has some peaks, so that these have a mean.
    for (name, part, unit) in [
        ("target_distance", None, "cm"),
        ("peak_delay", None, "ms"),
        ("peak_delay_spread", None, "ms"),
        ("peak_limb_speed", Some("right_hand"), "m/s"),
        ("peak_limb_speed_spread", Some("right_hand"), "%"),
    ] {
        assert_eq!(of(name, part).unit, unit, "{name}");
    }
}

/// The three bands have the three counts, which add up to those of all strikes.
fn assert_bands(results: &Results, controller: &str) {
    let all = group(results, controller, None);
    for name in &AIMED[..3] {
        let mut sum = 0.0;
        for band in ["7-12", "13-24", "25-36"] {
            let values = group(results, controller, Some(band));
            let names: Vec<&str> = values.iter().map(|m| m.name.as_str()).collect();
            assert_eq!(names, AIMED[..3], "{controller} {band}");
            sum += number(&values, name).expect("a count");
        }
        assert_eq!(Some(sum), number(&all, name), "{controller} {name}");
    }
}

/// The values of the checkpoint 4, whose level 2 has the whole helper, come last.
fn assert_single_values(results: &Results) {
    let of_controllers = results.values.len() - SINGLE.len();
    let last: Vec<&str> = results.values[of_controllers..]
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(last, SINGLE);
    for (name, value) in [
        ("level", 2.0),
        ("helper_factor", 1.0),
        ("level_passed", 1.0),
    ] {
        let measure = single(results, name);
        assert!((measure.value - value).abs() < 1e-12, "{name}");
        assert_eq!(text(measure, "task"), Some("strike"));
        assert_eq!(text(measure, "run"), Some("runs/strike"));
        assert_eq!(text(measure, "checkpoint_rule"), Some("newest passed"));
        let conditions = measure.conditions.as_ref();
        let checkpoint = conditions.and_then(|c| c.get("checkpoint"));
        assert_eq!(checkpoint, Some(&ConditionValue::Number(4.0)));
    }
}

/// The 100 recordings are the strikes of the task with the helper of the level, say what was asked, and
/// give every value of the policy again, bit for bit.
fn assert_recordings(results: &Results, repo: &Repo) -> TestResult {
    let (settings, files) = repo.task()?;
    let strikes = generated(&settings, &files, 60)?;
    let mut seeds: Vec<u64> = strikes.iter().map(|s| s.stage.scene.seed).collect();
    seeds.sort_unstable();
    assert_eq!(results.seeds, seeds);
    assert_eq!(fs::read_dir(repo.path("runs/rec"))?.count(), 100);
    let part = files.body.part_index("right_hand").ok_or("a right hand")?;
    let (mut totals, mut aimed) = (Totals::default(), Vec::new());
    for (number, Generated { stage, planned }) in (1..).zip(strikes) {
        let name = format!("strike-{number:03}");
        let episode = recorded(repo, &name)?;
        let header = episode.header();
        let target = placed(
            &[planned],
            &Driver::new(&stage, &standard())?,
            &files.body,
            part,
        )?;
        let expected = Scene {
            helper: Some(settings.helper),
            ..stage.scene
        };
        assert_eq!(header.scene, expected, "{name}");
        assert_eq!(header.body, files.body, "{name}");
        assert_eq!(header.controller, "policy runs/strike/4");
        let aim = aim_of(header)?;
        assert_eq!(aim.target, target[0].target, "{name}");
        let asked = (planned.due, planned.notice);
        assert_eq!((aim.due_step, aim.notice_steps), asked, "{name}");
        aimed.push(Aimed::of(&episode, &aim)?);
        let reference = episode::reference(header, &repo.path("data"))?;
        totals = totals
            + Totals::of(&Input {
                episode: &episode,
                strikes: StrikeMode::Attempts(&[aim.attempt()]),
                reference: reference.as_ref(),
            })?;
    }
    let none = Conditions::new(std::collections::BTreeMap::new());
    let mut again: Vec<Measure> = totals.measures(&none)?;
    again.extend(aim_measures(&aimed, 60, &none));
    assert_eq!(bits(group(results, "policy", None)), bits(&again));
    for (name, band) in [("7-12", 7..=12), ("13-24", 13..=24), ("25-36", 25..=36)] {
        let told = |a: &&Aimed| band.contains(&a.notice_steps);
        let of_band: Vec<Aimed> = aimed.iter().filter(told).cloned().collect();
        let again = aim_counts(&of_band, &none);
        let found = group(results, "policy", Some(name));
        assert_eq!(bits(found), bits(&again), "{name}");
    }
    Ok(())
}

fn recorded(repo: &Repo, name: &str) -> ResultOf<Episode> {
    let file = fs::File::open(repo.path(&format!("runs/rec/{name}.episode.msgpack")))?;
    let mut reader = EpisodeReader::new(BufReader::new(file))?;
    let steps = reader.by_ref().collect::<Result<Vec<_>, _>>()?;
    let reason = reader.end().ok_or("no end record")?.reason;
    Ok(Episode::new(reader.header().clone(), steps, reason)?)
}

/// The strike as the conditions of a recording say it; they hold nothing else but the level.
fn aim_of(header: &Header) -> ResultOf<Aim> {
    let conditions = header.conditions.as_ref().ok_or("conditions")?;
    assert_eq!(conditions.iter().count(), 7);
    let number = |name: &str| match conditions.get(name) {
        Some(ConditionValue::Number(number)) => Ok(*number),
        other => Err(format!("{name} is {other:?}")),
    };
    assert_eq!((number("level")?, number("helper_factor")?), (2.0, 1.0));
    let (due, from) = (number("strike_due_step")?, number("strike_notice_step")?);
    let axis = |name: &str| -> ResultOf<f32> { Ok(number(name)?.to_string().parse()?) };
    Ok(Aim {
        part: "right_hand".to_owned(),
        due_step: due.to_string().parse()?,
        notice_steps: (due + 1.0 - from).to_string().parse()?,
        target: [
            axis("strike_target_x")?,
            axis("strike_target_y")?,
            axis("strike_target_z")?,
        ],
    })
}
