//! The dialogue of `motion compare look`: the questions, the answers and their order. It knows
//! neither the terminal nor the viewer.

use std::fmt;
use std::io::{self, Write};

use anyhow::Context;
use motion_compare::look::Preference;
use motion_compare::recordings::Side;
use motion_viewer::error::ViewerError;

#[cfg(test)]
mod tests;

/// What was answered to every question.
#[derive(Debug)]
pub struct Answers {
    /// One answer per scene, in the order of the scenes.
    pub scenes: Vec<Preference>,
    /// The answer over all scenes.
    pub overall: Preference,
}

/// In an error of `show`: showing the pair again would not help, so the dialogue ends.
#[derive(Debug, Clone, Copy)]
pub struct Final(pub &'static str);

impl fmt::Display for Final {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// The keys of a question, each with what it means. `None` stops.
type Keys<T> = [(&'static str, Option<T>)];

/// What follows from the answer about a pair.
#[derive(Clone, Copy)]
enum Next {
    Judged(Preference),
    ShowAgain,
}

const OF_A_PAIR: &Keys<Next> = &[
    ("8", Some(Next::Judged(Preference::P08))),
    ("10", Some(Next::Judged(Preference::P10))),
    ("0", Some(Next::Judged(Preference::NoDifference))),
    ("r", Some(Next::ShowAgain)),
    ("q", None),
];

/// Nobody can judge what was not shown.
const OF_AN_UNSEEN_PAIR: &Keys<Next> = &[("r", Some(Next::ShowAgain)), ("q", None)];

const OVER_ALL: &Keys<Preference> = &[
    ("8", Some(Preference::P08)),
    ("10", Some(Preference::P10)),
    ("0", Some(Preference::NoDifference)),
    ("q", None),
];

/// What the overall answer is called where the answers of the scenes have their names.
const ALL_SCENES: &str = "over all ten scenes";

const TO_WRITE: &Keys<()> = &[("y", Some(())), ("n", None), ("q", None)];

/// Shows each pair and asks about it, then asks over all of them, and at last whether to write the
/// answers to `path`. `show` takes the index of the scene. `next_line` gives `None` at the end of
/// the input and after Ctrl+C.
///
/// Gives `None` when it was stopped, or when the answers are not to be written.
///
/// # Errors
/// Input that cannot be read, output that cannot be written, and an error of `show` that showing
/// again cannot repair: a missing `uvx`, or one with [`Final`].
pub fn ask(
    scenes: &[&str],
    path: &str,
    next_line: &mut dyn FnMut() -> io::Result<Option<String>>,
    out: &mut dyn Write,
    show: &mut dyn FnMut(usize) -> anyhow::Result<()>,
) -> anyhow::Result<Option<Answers>> {
    let mut dialogue = Dialogue { next_line, out };
    let mut answers = Vec::with_capacity(scenes.len());
    for (index, scene) in scenes.iter().enumerate() {
        let title = format!(
            "{} of {} · {scene} · left: {} · right: {}",
            index + 1,
            scenes.len(),
            Side::P08.title(),
            Side::P10.title()
        );
        let Some(answer) = dialogue.pair(scene, &title, &mut || show(index))? else {
            return Ok(None);
        };
        dialogue.say_back(scene, answer)?;
        answers.push(answer);
    }
    let question = "\nOver all ten scenes, which do you prefer? \
                    [8] P08  [10] P10  [0] no difference  [q] stop";
    let Some(overall) = dialogue.choose(question, OVER_ALL)? else {
        return Ok(None);
    };
    dialogue.say_back(ALL_SCENES, overall)?;
    let answers = Answers {
        scenes: answers,
        overall,
    };
    dialogue.list(scenes, &answers)?;
    let question = format!("Write these answers to {path}? [y] yes  [n] no");
    let is_yes = dialogue.choose(&question, TO_WRITE)?.is_some();
    Ok(is_yes.then_some(answers))
}

struct Dialogue<'a> {
    next_line: &'a mut dyn FnMut() -> io::Result<Option<String>>,
    out: &'a mut dyn Write,
}

impl Dialogue<'_> {
    /// Shows a pair until it is judged. `None` is a stop.
    fn pair(
        &mut self,
        scene: &str,
        title: &str,
        show: &mut dyn FnMut() -> anyhow::Result<()>,
    ) -> anyhow::Result<Option<Preference>> {
        // In this scene the walk is not the point.
        let verb = if scene == "walk-punch" {
            "moves"
        } else {
            "walks"
        };
        loop {
            // Before the viewer opens, so that it is clear what it shows.
            writeln!(self.out, "\n{title}")?;
            self.out.flush()?;
            let next = match show() {
                Ok(()) => {
                    let question = format!(
                        "Which {verb} better? \
                         [8] P08  [10] P10  [0] no difference  [r] show again  [q] stop"
                    );
                    self.choose(&question, OF_A_PAIR)?
                }
                Err(error) if is_final(&error) => return Err(error),
                Err(error) => {
                    let question = format!(
                        "This pair could not be shown: {error:#}\n\
                         [r] show again  [q] stop"
                    );
                    self.choose(&question, OF_AN_UNSEEN_PAIR)?
                }
            };
            match next {
                Some(Next::ShowAgain) => {}
                Some(Next::Judged(answer)) => return Ok(Some(answer)),
                None => return Ok(None),
            }
        }
    }

    /// Asks until the answer is one of `keys`, in either case. `None` is a stop, also by the end of
    /// the input.
    fn choose<T: Copy>(&mut self, question: &str, keys: &Keys<T>) -> anyhow::Result<Option<T>> {
        loop {
            writeln!(self.out, "{question}")?;
            self.out.flush()?;
            let line = (self.next_line)().context("cannot read the answer")?;
            let Some(line) = line else {
                return Ok(None);
            };
            let answer = line.trim();
            let mut keys = keys.iter();
            if let Some((_, meaning)) = keys.find(|(key, _)| key.eq_ignore_ascii_case(answer)) {
                return Ok(*meaning);
            }
            writeln!(self.out, "`{answer}` is no answer to this question.")?;
        }
    }

    /// Lists all answers, so that a slip is seen before they are written.
    fn list(&mut self, scenes: &[&str], answers: &Answers) -> io::Result<()> {
        writeln!(self.out, "\nYour answers:")?;
        for (scene, answer) in scenes.iter().zip(&answers.scenes) {
            writeln!(self.out, "  {scene:<20} {}", answer.text())?;
        }
        let overall = answers.overall.text();
        writeln!(self.out, "  {ALL_SCENES:<20} {overall}\n")
    }

    /// Says how an answer was understood, so that a slip is noticed at once.
    fn say_back(&mut self, name: &str, answer: Preference) -> io::Result<()> {
        writeln!(self.out, "{name}: {}", answer.text())
    }
}

/// Whether showing the pair again cannot repair `error`.
fn is_final(error: &anyhow::Error) -> bool {
    error.downcast_ref::<Final>().is_some() || is_no_uvx(error)
}

/// Whether `uvx` is missing.
pub fn is_no_uvx(error: &anyhow::Error) -> bool {
    let mut causes = error.chain();
    causes.any(|cause| matches!(cause.downcast_ref(), Some(ViewerError::NoUvx)))
}
