//! What `look.json` holds, and how it is read back.

use motion_compare::look::{self, Judgement, Preference};
use motion_compare::recordings::{FIXED_SCENES, Pair, Recording, Side, check_pair, file_name};
use motion_formats::results::{self, Results};

use crate::support::change::{Point, find, remove, set, set_condition, sides, source};
use crate::support::episodes::episode;
use crate::support::results::{Files, conditions_of, text};

const FLAT: Point<'_> = &[("scene", "walk-flat")];

/// The ten pairs. Every recording has a hash of its own, but `other` changes that of one.
fn pairs(other: Option<(&str, Side)>) -> Vec<Pair> {
    let files = Files::of_episodes();
    let sides = sides(files.r1, files.r3).unwrap();
    let pair = |(place, scene): (usize, &'static str)| {
        let [p08, p10] = [(Side::P08, 8), (Side::P10, 10)].map(|(side, digit)| {
            let changed = usize::from(other == Some((scene, side)));
            Recording {
                file: file_name(scene),
                sha256: format!("{:064x}", 1000 * (changed + 1) + 100 * place + digit),
                episode: episode(scene, side),
            }
        });
        check_pair(&sides, scene, &p08, &p10).unwrap()
    };
    FIXED_SCENES.into_iter().enumerate().map(pair).collect()
}

/// The answer to the scene at `place`: all three occur.
fn answer(place: usize) -> Preference {
    [Preference::P10, Preference::P08, Preference::NoDifference][place % 3]
}

/// A `look.json` of the ten pairs.
fn looked() -> Results {
    let pairs = pairs(None).into_iter().enumerate();
    let answers: Vec<_> = pairs.map(|(place, pair)| (pair, answer(place))).collect();
    let mut results = Files::valid().look.unwrap();
    results.values = look::values(&answers, Preference::P10);
    results
}

// AC: MP-11.1
#[test]
fn ten_answers_and_the_overall_one_are_the_values() {
    let results = looked();
    results::validate(&results).unwrap();
    let pairs = pairs(None);
    assert_eq!(results.values.len(), 11);
    for (place, (value, pair)) in results.values.iter().zip(&pairs).enumerate() {
        let (number, words) = [(1.0, "P10"), (0.0, "P08"), (0.0, "no difference")][place % 3];
        assert_eq!(value.name, "prefers_p10");
        assert_eq!(value.value.total_cmp(&number), std::cmp::Ordering::Equal);
        assert_eq!(value.unit, "1");
        let conditions = conditions_of(&[
            ("scene", text(FIXED_SCENES[place])),
            ("answer", text(words)),
            ("p08_sha256", text(pair.sha256(Side::P08))),
            ("p10_sha256", text(pair.sha256(Side::P10))),
        ]);
        assert_eq!(value.conditions, conditions);
    }
    let overall = &results.values[10];
    assert_eq!(overall.name, "prefers_p10");
    assert_eq!(overall.value.total_cmp(&1.0), std::cmp::Ordering::Equal);
    assert_eq!(overall.unit, "1");
    assert_eq!(
        overall.conditions,
        conditions_of(&[("answer", text("P10"))])
    );
}

// AC: MP-11.1
#[test]
fn a_judgement_is_read_back() {
    for overall in [Preference::P08, Preference::P10, Preference::NoDifference] {
        let mut results = looked();
        *results.values.last_mut().unwrap() = look::values(&[], overall).remove(0);
        let judgement = Judgement::of(&source("look.json", results)).unwrap();
        assert_eq!(judgement.overall(), overall);
        assert_eq!(judgement.scenes(), 10);
        judgement.check(&pairs(None)).unwrap();
    }
}

/// Asserts that the changed judgement is refused, with every one of `words` in the message.
fn assert_refused(change: impl FnOnce(&mut Results), words: &[&str]) {
    let mut results = looked();
    change(&mut results);
    let message = Judgement::of(&source("look.json", results))
        .unwrap_err()
        .to_string();
    for word in words.iter().chain(&["look.json", "`prefers_p10`"]) {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }
}

// AC: MP-11.1
#[test]
fn a_judgement_of_other_than_the_ten_scenes_is_refused() {
    assert_refused(
        |results| remove(results, "prefers_p10", FLAT),
        &["`walk-flat`", "is missing"],
    );
    for (scene, says) in [
        ("walk-stairs", "no fixed scene"),
        ("walk-bumps-1", "more than once"),
    ] {
        assert_refused(
            |results| {
                let mut eleventh = find(results, "prefers_p10", FLAT).clone();
                set_condition(&mut eleventh, "scene", text(scene));
                results.values.push(eleventh);
            },
            &[scene, says],
        );
    }
}

// AC: MP-11.1
#[test]
fn an_answer_that_is_unknown_or_does_not_fit_its_number_is_refused() {
    // The scene and the overall value both have the answer P10.
    for (point, place) in [(FLAT, "walk-flat"), (&[], "answer")] {
        assert_refused(
            |results| {
                let value = find(results, "prefers_p10", point);
                set_condition(value, "answer", text("P09"));
            },
            &["P09", place],
        );
        for number in [0.0, 0.5, 2.0] {
            assert_refused(
                |results| set(results, "prefers_p10", point, number),
                &["`P10`", &format!("is {number}"), place],
            );
        }
    }
    for scene in ["walk-bumps-1", "walk-bumps-2"] {
        assert_refused(
            |results| set(results, "prefers_p10", &[("scene", scene)], 1.0),
            &[scene, "is 1"],
        );
    }
}

// AC: MP-11.1
#[test]
fn a_judgement_without_an_answer_or_a_hash_is_refused() {
    for missing in ["answer", "p08_sha256", "p10_sha256"] {
        assert_refused(
            |results| {
                let value = find(results, "prefers_p10", FLAT);
                let kept: Vec<_> = ["scene", "answer", "p08_sha256", "p10_sha256"]
                    .into_iter()
                    .filter(|name| *name != missing)
                    .map(|name| (name, text("P10")))
                    .collect();
                value.conditions = conditions_of(&kept);
                set_condition(value, "scene", text("walk-flat"));
            },
            &["walk-flat", &format!("`{missing}`")],
        );
    }
}

// AC: MP-11.1
#[test]
fn a_judgement_of_other_recordings_is_refused() {
    let judgement = Judgement::of(&source("look.json", looked())).unwrap();
    for (side, key) in [(Side::P08, "p08_sha256"), (Side::P10, "p10_sha256")] {
        let error = judgement.check(&pairs(Some(("walk-bumps-4", side))));
        let message = error.unwrap_err().to_string();
        for word in ["look.json", "`walk-bumps-4`", key, side.name()] {
            assert!(message.contains(word), "`{word}` is not in: {message}");
        }
    }
    let nine = &pairs(None)[..9];
    let message = judgement.check(nine).unwrap_err().to_string();
    assert!(message.contains("`walk-punch`"), "{message}");
    assert!(message.contains("no pair of recordings"), "{message}");
    assert!(!message.contains("hash"), "{message}");
}
