use std::cell::RefCell;
use std::collections::VecDeque;

use anyhow::anyhow;
use motion_compare::recordings::FIXED_SCENES;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ALL_KEYS: &str = "[8] P08  [10] P10  [0] no difference  [r] show again  [q] stop";
const ONLY_AGAIN: &str = "[r] show again  [q] stop";
const OVERALL: &str = "Over all ten scenes, which do you prefer? \
                       [8] P08  [10] P10  [0] no difference  [q] stop";

/// What a dialogue came to.
struct Held {
    result: anyhow::Result<Option<Answers>>,
    text: String,
    /// The pairs that were shown, in order.
    shown: Vec<usize>,
    /// How many lines nobody asked for.
    left: usize,
}

/// Holds the dialogue about `scenes` with these lines and then the end of the input. `failures`
/// are the errors of the first showings; those after them succeed.
fn held(scenes: &[&str], lines: &[&str], failures: Vec<Option<anyhow::Error>>) -> Held {
    let mut lines: VecDeque<_> = lines.iter().map(ToString::to_string).collect();
    let mut failures = VecDeque::from(failures);
    let (mut out, mut shown) = (Vec::new(), Vec::new());
    let result = ask(
        scenes,
        "new/look.json",
        &mut || Ok(lines.pop_front()),
        &mut out,
        &mut |index| {
            shown.push(index);
            failures.pop_front().flatten().map_or(Ok(()), Err)
        },
    );
    Held {
        result,
        text: String::from_utf8_lossy(&out).into_owned(),
        shown,
        left: lines.len(),
    }
}

fn answers(held: Held) -> Result<Answers, Box<dyn std::error::Error>> {
    Ok(held.result?.ok_or("the dialogue was stopped")?)
}

// AC: MP-11.1
#[test]
fn every_answer_comes_back_in_its_place() -> TestResult {
    let keys = [
        "8", "10", "0", "10", "10", "0", "8", "8", "0", "10", "8", "y",
    ];
    let held = held(&FIXED_SCENES, &keys, Vec::new());
    assert_eq!(held.shown, (0..10).collect::<Vec<_>>());
    let (listed, after) = held.text.split_once("Write these").ok_or("not asked")?;
    assert_eq!(after, " answers to new/look.json? [y] yes  [n] no\n");
    let listed = listed.rsplit_once(OVERALL).ok_or("not asked")?.1;
    for (name, answer) in [
        ("walk-flat", "P08"),
        ("walk-bumps-1", "P10"),
        ("walk-bumps-2", "no difference"),
        ("walk-punch", "P10"),
        ("over all ten scenes", "P08"),
    ] {
        let found = listed.lines().find(|line| line.contains(name));
        assert!(found.is_some_and(|line| line.ends_with(answer)), "{listed}");
    }
    let Answers { scenes, overall } = answers(held)?;
    let (a, b, none) = (Preference::P08, Preference::P10, Preference::NoDifference);
    assert_eq!(scenes, [a, b, none, b, b, none, a, a, none, b]);
    assert_eq!(overall, a);
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_pair_is_shown_before_its_question() -> TestResult {
    let events = RefCell::new(Vec::new());
    let mut lines = ["0", "0"].into_iter();
    let result = ask(
        &FIXED_SCENES[..2],
        "look.json",
        &mut || {
            events.borrow_mut().push("line".to_owned());
            Ok(lines.next().map(str::to_owned))
        },
        &mut io::sink(),
        &mut |index| {
            events.borrow_mut().push(format!("show {index}"));
            Ok(())
        },
    )?;
    assert!(result.is_none());
    let expected = ["show 0", "line", "show 1", "line", "line"];
    assert_eq!(events.into_inner(), expected);
    Ok(())
}

// AC: MP-11.1
#[test]
fn the_title_is_there_before_each_showing() -> TestResult {
    let screen = RefCell::new(Vec::new());
    let before = RefCell::new(Vec::new());
    let mut lines = ["r", "10", "r", "8"].into_iter();
    ask(
        &FIXED_SCENES[..2],
        "look.json",
        &mut || Ok(lines.next().map(str::to_owned)),
        &mut Shared(&screen),
        &mut |_| {
            let text = String::from_utf8_lossy(&screen.borrow()).into_owned();
            before.borrow_mut().push(text);
            Ok(())
        },
    )?;
    let before = before.into_inner();
    assert_eq!(before.len(), 4);
    for (text, title) in before.iter().zip(["1 of 2", "1 of 2", "2 of 2", "2 of 2"]) {
        let last = text.lines().last().ok_or("nothing was written")?;
        assert!(last.starts_with(title), "{text}");
    }
    Ok(())
}

/// Text that can be read while it is written.
struct Shared<'a>(&'a RefCell<Vec<u8>>);

impl Write for Shared<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// AC: MP-11.1
#[test]
fn every_answer_is_said_back_at_once() {
    let held = held(&FIXED_SCENES[..3], &["10", "r", "8", "0", "10"], Vec::new());
    let of_lines = [
        "walk-flat: P10",
        "walk-bumps-1: P08",
        "walk-bumps-2: no difference",
    ];
    let mut rest = held.text.as_str();
    for line in of_lines.into_iter().chain(["over all ten scenes: P10"]) {
        // Each comes after its question and before anything else.
        let (_, after) = rest.split_once("[q] stop\n").expect("a question");
        let after = after.strip_prefix("\n2 of 3").map_or(after, |again| {
            again.split_once("[q] stop\n").expect("asked again").1
        });
        assert!(after.starts_with(&format!("{line}\n")), "{line}: {after}");
        rest = after;
    }
}

/// How many bytes were written, and how many of them had been when it was last flushed.
#[derive(Default)]
struct Written {
    all: usize,
    flushed: usize,
}

struct Screen<'a>(&'a RefCell<Written>);

impl Write for Screen<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().all += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut written = self.0.borrow_mut();
        written.flushed = written.all;
        Ok(())
    }
}

// AC: MP-11.1
#[test]
fn everything_is_on_the_screen_before_it_waits() -> TestResult {
    let written = RefCell::new(Written::default());
    let seen = || {
        let written = written.borrow();
        assert_eq!(written.flushed, written.all);
    };
    let mut lines = ["x", "r", "0", "0", "y"].into_iter();
    let result = ask(
        &FIXED_SCENES[..1],
        "look.json",
        &mut || {
            seen();
            Ok(lines.next().map(str::to_owned))
        },
        &mut Screen(&written),
        &mut |_| {
            seen();
            Ok(())
        },
    )?;
    assert!(result.is_some());
    assert!(written.borrow().all > 0);
    Ok(())
}

// AC: MP-11.1
#[test]
fn the_question_names_the_scene_and_both_sides() {
    let held = held(&FIXED_SCENES, &["0"; 10], Vec::new());
    let title = "3 of 10 · walk-bumps-2 · left: P08, no learning · right: P10, learned\n";
    let question = format!("{title}Which walks better? {ALL_KEYS}\n");
    assert!(held.text.contains(&question), "{}", held.text);
    let title = "10 of 10 · walk-punch · left: P08, no learning · right: P10, learned\n";
    let question = format!("{title}Which moves better? {ALL_KEYS}\n");
    assert!(held.text.contains(&question), "{}", held.text);
    assert_eq!(held.text.matches("Which moves").count(), 1);
}

// AC: MP-11.1
#[test]
fn what_is_no_answer_is_asked_again_and_nothing_is_shown_again() -> TestResult {
    // The question over all scenes has no `r`, and the last one takes no preference.
    let keys = [
        "x", "", "9", "8 10", "y", "10\r\n", "r", "y", " 8 ", "8", "", "Y",
    ];
    let held = held(&FIXED_SCENES[..1], &keys, Vec::new());
    assert_eq!(held.shown, [0]);
    assert_eq!(held.text.matches("Which walks better?").count(), 6);
    assert_eq!(held.text.matches(OVERALL).count(), 3);
    assert_eq!(held.text.matches("Write these answers").count(), 3);
    assert!(held.text.contains("`8 10` is no answer"), "{}", held.text);
    let answers = answers(held)?;
    assert_eq!(answers.scenes, [Preference::P10]);
    assert_eq!(answers.overall, Preference::P08);
    Ok(())
}

// AC: MP-11.1
#[test]
fn r_shows_the_pair_again() -> TestResult {
    let keys = ["r", "R", "10", "8", "0", "y"];
    let held = held(&FIXED_SCENES[..2], &keys, Vec::new());
    assert_eq!(held.shown, [0, 0, 0, 1]);
    assert_eq!(answers(held)?.scenes, [Preference::P10, Preference::P08]);
    Ok(())
}

// AC: MP-11.1
#[test]
fn every_stop_gives_no_answers() -> TestResult {
    let whole = ["8", "8", "8", "y"];
    for before in 0..4 {
        for stop in [Some("q"), Some("Q\r"), None] {
            let mut lines = whole[..before].to_vec();
            lines.extend(stop);
            if stop.is_some() {
                lines.push("y");
            }
            let held = held(&FIXED_SCENES[..2], &lines, Vec::new());
            assert!(held.result?.is_none(), "{stop:?} after {before} answers");
            // Nothing after a stop is read.
            assert_eq!(held.left, usize::from(stop.is_some()));
        }
    }
    for no in ["n", "N"] {
        let held = held(&FIXED_SCENES[..2], &["8", "8", "8", no], Vec::new());
        assert!(held.result?.is_none(), "{no}");
    }
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_pair_that_was_not_shown_cannot_be_judged() -> TestResult {
    let failures = vec![
        Some(anyhow!("no window").context("the viewer failed")),
        Some(anyhow!("no window again")),
    ];
    let keys = ["10", "8", "0", "r", "10", "r", "8", "0", "y"];
    let held = held(&FIXED_SCENES[..1], &keys, failures);
    assert_eq!(held.shown, [0, 0, 0]);
    assert_eq!(held.text.matches(ALL_KEYS).count(), 1, "{}", held.text);
    let of_failed = |line: &&str| line.ends_with(ONLY_AGAIN) && !line.contains("[8]");
    let asked = held.text.lines().filter(of_failed).count();
    assert_eq!(asked, 6, "{}", held.text);
    assert!(held.text.contains("the viewer failed: no window"));
    assert_eq!(answers(held)?.scenes, [Preference::P08]);
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_pair_that_fails_when_shown_again_cannot_be_judged_either() -> TestResult {
    let failures = vec![None, Some(anyhow!("no window"))];
    let held = held(&FIXED_SCENES[..1], &["r", "10", "q"], failures);
    assert_eq!(held.shown, [0, 0]);
    assert_eq!(held.left, 0);
    assert!(held.result?.is_none());
    Ok(())
}

// AC: MP-11.1
#[test]
fn what_showing_again_cannot_repair_ends_the_dialogue() -> TestResult {
    for (failure, words) in [
        (
            anyhow::Error::new(ViewerError::NoUvx).context("no viewer"),
            "`uvx` was not found",
        ),
        (
            anyhow!("it changed").context(Final("not shown")),
            "not shown: it changed",
        ),
        (anyhow!(Final("stopped")), "stopped"),
    ] {
        let held = held(&FIXED_SCENES, &["10", "10"], vec![None, Some(failure)]);
        assert_eq!(held.shown, [0, 1]);
        assert_eq!(held.left, 1, "it asked for more");
        // The title of the second pair comes before its viewer, but no question after it.
        let after = held.text.split_once("2 of 10").ok_or("no title")?.1;
        assert!(!after.contains("[q]"), "{after}");
        let error = held.result.err().ok_or("it went on")?;
        assert!(format!("{error:#}").contains(words), "{error:#}");
    }
    Ok(())
}

// AC: MP-11.1
#[test]
fn input_that_cannot_be_read_is_an_error() {
    let mut broken = || Err(io::Error::other("a broken pipe"));
    let mut show = |_| Ok(());
    let result = ask(
        &FIXED_SCENES,
        "look.json",
        &mut broken,
        &mut io::sink(),
        &mut show,
    );
    let error = format!("{:#}", result.expect_err("nothing was read"));
    assert!(error.contains("a broken pipe"), "{error}");
}
