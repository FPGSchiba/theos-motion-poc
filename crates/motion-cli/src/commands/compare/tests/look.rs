//! What `motion compare look` does around its dialogue. A closure stands in for the viewer.

use std::cell::Cell;

use anyhow::anyhow;
use motion_compare::Sides;
use motion_compare::look::Preference;
use motion_formats::results::Question;
use motion_viewer::replay::Titled;

use super::super::ask::{Answers, Final};
use super::super::look::{seeds, session, show, text};
use super::super::terminal::Lines;
use super::*;

/// The lines of `input`, as from a pipe.
fn lines(input: &str) -> anyhow::Result<Lines> {
    Lines::of(io::Cursor::new(input.to_owned()), false)
}

/// Writes the inputs below `root` and loads them.
fn loaded(root: &Path) -> Result<(Sides, Vec<Scene>), Box<dyn std::error::Error>> {
    write_inputs(root)?;
    Ok(args(root)?.sides.load()?)
}

// AC: MP-11.1
#[test]
fn the_answers_are_a_judgement_of_these_recordings() -> TestResult {
    let root = tempfile::tempdir()?;
    let (sides, scenes) = loaded(root.path())?;
    let mut preferences = vec![Preference::P08; 10];
    preferences[1] = Preference::P10;
    preferences[9] = Preference::NoDifference;
    let answers = Answers {
        scenes: preferences.clone(),
        overall: Preference::P10,
    };
    let provenance = motion_provenance::of_process()?;

    let text = text(&scenes, &answers, sides.physics().clone(), provenance)?;

    let path = root.path().join("look.json");
    fs::write(&path, &text)?;
    let look = source(&path)?;
    assert_eq!(look.results.question, Some(Question::R3));
    let mut seeds: Vec<_> = scenes.iter().map(|scene| scene.pair.seed()).collect();
    seeds.sort_unstable();
    seeds.dedup();
    assert_eq!(look.results.seeds, seeds);
    for ((scene, preference), value) in scenes.iter().zip(preferences).zip(&look.results.values) {
        let conditions = format!("{:?}", value.conditions);
        assert!(conditions.contains(scene.pair.scene()), "{conditions}");
        assert!(conditions.contains(preference.text()), "{conditions}");
    }
    let pairs: Vec<Pair> = scenes.iter().map(|scene| scene.pair.clone()).collect();
    let judgement = Judgement::of(&look)?;
    judgement.check(&pairs)?;
    assert_eq!(judgement.overall(), Preference::P10);
    // `motion compare` takes it: the question and the physics settings are the right ones.
    let r2 = source(&root.path().join("docs/results/r2.json"))?;
    Inputs::new(sides, r2, Some(look))?;
    Ok(())
}

// AC: MP-11.1
#[test]
fn the_seeds_are_sorted_and_each_is_there_once() -> TestResult {
    let root = tempfile::tempdir()?;
    let (_, scenes) = loaded(root.path())?;
    let mut expected: Vec<_> = scenes.iter().map(|scene| scene.pair.seed()).collect();
    expected.sort_unstable();
    expected.dedup();
    assert!(expected.len() > 1);
    // The scenes twice and from the last to the first.
    let (_, again) = args(root.path())?.sides.load()?;
    let scenes: Vec<Scene> = scenes.into_iter().chain(again).rev().collect();
    assert_eq!(seeds(&scenes), expected);
    Ok(())
}

// AC: MP-11.1
#[test]
fn only_a_yes_writes_and_every_stop_says_that_nothing_was_written() -> TestResult {
    let root = tempfile::tempdir()?;
    let (sides, scenes) = loaded(root.path())?;
    let to = Output::new("--out", &root.path().join("look.json"))?;
    let hold = |input: &str, failure: Option<&'static str>| {
        let view = |_: &Titled, _: &Titled| match failure {
            Some(text) => Err(anyhow!(Final(text))),
            None => Ok(()),
        };
        let (physics, lines) = (sides.physics(), lines(input)?);
        session(&scenes, physics, &to, &lines, &mut io::sink(), &view)
    };
    let answers = "8\n".repeat(11);
    let yes = format!("{answers}y\n");
    for (input, failure) in [
        ("8\nq\n", None),
        (answers.as_str(), None),
        (&format!("{answers}n\n"), None),
        (&yes, Some("no window")),
    ] {
        let error = hold(input, failure).expect_err("a stop");
        let message = format!("{error:#}");
        for words in ["nothing was written", failure.unwrap_or_default()] {
            assert!(message.contains(words), "{input:?}: {message}");
        }
        assert!(!to.path.exists(), "{input:?}");
    }

    hold(&yes, None)?;

    let look = source(&to.path)?;
    assert_eq!(Judgement::of(&look)?.overall(), Preference::P08);
    // A file that came while the questions were asked is not replaced either.
    let before = fs::read(&to.path)?;
    let error = hold(&yes.replace('8', "10"), None).expect_err("it is there");
    let message = format!("{error:#}");
    assert!(message.contains("nothing was written"), "{message}");
    assert_eq!(fs::read(&to.path)?, before);
    Ok(())
}

// AC: MP-11.1
#[test]
fn ctrl_c_while_the_viewer_is_open_ends_it_however_the_viewer_ended() -> TestResult {
    let root = tempfile::tempdir()?;
    let (_, scenes) = loaded(root.path())?;
    for fails in [false, true] {
        let lines = lines("")?;
        let stop = lines.stop();
        let view = |_: &Titled, _: &Titled| {
            stop.stop();
            if fails {
                Err(anyhow!("closed"))
            } else {
                Ok(())
            }
        };
        let error = show(&scenes[0], &lines, &view).expect_err("it was stopped");
        assert!(error.downcast_ref::<Final>().is_some(), "{error:#}");
        assert!(error.to_string().contains("Ctrl+C"), "{error:#}");
    }
    Ok(())
}

// AC: MP-11.1
#[test]
fn after_ctrl_c_no_viewer_is_opened() -> TestResult {
    let root = tempfile::tempdir()?;
    let (_, scenes) = loaded(root.path())?;
    let lines = lines("")?;
    lines.stop().stop();
    let was_opened = Cell::new(false);
    let view = |_: &Titled, _: &Titled| {
        was_opened.set(true);
        Ok(())
    };
    let error = show(&scenes[0], &lines, &view).expect_err("it was stopped");
    assert!(error.downcast_ref::<Final>().is_some(), "{error:#}");
    assert!(!was_opened.get());
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_recording_that_changed_or_is_gone_can_be_shown_once_it_is_back() -> TestResult {
    let root = tempfile::tempdir()?;
    let (_, scenes) = loaded(root.path())?;
    let (scene, other) = (&scenes[0], &scenes[9]);
    let lines = lines("")?;
    let count = Cell::new(0);
    let view = |_: &Titled, _: &Titled| {
        count.set(count.get() + 1);
        Ok(())
    };
    let checked = fs::read(&scene.p10)?;
    let refused = |words: &str| {
        let error = show(scene, &lines, &view).expect_err("it is not the one that was checked");
        assert!(error.downcast_ref::<Final>().is_none(), "{error:#}");
        let message = format!("{error:#}");
        assert!(message.contains(words), "{message}");
        assert_eq!(count.get(), 0, "it was shown");
    };
    fs::copy(&other.p10, &scene.p10)?;
    refused("changed since it was checked");
    fs::remove_file(&scene.p10)?;
    refused("cannot read");

    fs::write(&scene.p10, checked)?;
    show(scene, &lines, &view)?;
    assert_eq!(count.get(), 1);
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_viewer_that_fails_can_be_opened_again() -> TestResult {
    let root = tempfile::tempdir()?;
    let (_, scenes) = loaded(root.path())?;
    let failed = |_: &Titled, _: &Titled| Err(anyhow!("no window"));
    let error = show(&scenes[0], &lines("")?, &failed).expect_err("it failed");
    assert!(error.downcast_ref::<Final>().is_none(), "{error:#}");
    Ok(())
}
