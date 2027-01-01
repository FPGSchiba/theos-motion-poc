//! The judged values of the report and how each is written.
//!
//! A new measure is one more [`Shape`] in [`SHAPES`]; a test looks for every measure of the table.

use motion_formats::results::{Measure, Question};

use super::numbers;
use crate::error::CompareError;
use crate::find::{Values, number_of, one, text_of, unknown_text};
use crate::look::Preference;
use crate::measures::{Entry, Verdict, table};

/// How a judged value is written.
#[derive(Clone, Copy)]
struct Shape {
    question: Question,
    /// The name of the value.
    name: &'static str,
    form: Form,
    decimals: usize,
    /// The numbers that the value is judged by. Tests hold them and `needed` against the rules.
    limits: Limits,
    /// The limit in the words of the parts; empty when they do not name it.
    needed: &'static str,
}

#[derive(Clone, Copy)]
enum Form {
    /// The number with this text behind it.
    Number(&'static str),
    /// The smaller one of the two spreads.
    VariesLess,
    /// What Jann prefers.
    Preference,
}

#[derive(Clone, Copy)]
enum Limits {
    Fixed(&'static [f64]),
    /// The report has the number.
    LimitValue,
}

const BEST_SHARE: Shape = Shape {
    question: Question::R1,
    name: "best_helper_share",
    form: Form::Number(" %"),
    decimals: 1,
    limits: Limits::Fixed(&[70.0, 90.0]),
    needed: "",
};

/// R4 is no part of the answer, so its measures have no words for one.
const ON_TARGET: Shape = Shape {
    question: Question::R4,
    name: "strikes_on_target",
    form: Form::Number(" of 100 strikes"),
    decimals: 0,
    limits: Limits::Fixed(&[99.0]),
    needed: "",
};

/// The numbers that the spread of the peak speed is graded by.
const SPREAD_LIMITS: [f64; 4] = [1.0, 3.0, 12.0, 20.0];

/// The value that tells the second row of the falls from the first.
const FIXED_FALLS: &str = "falls";

/// Every judged value, in the order of the page.
const SHAPES: [Shape; 15] = [
    BEST_SHARE,
    Shape {
        name: "peak_limb_speed_spread",
        limits: Limits::Fixed(&SPREAD_LIMITS),
        ..BEST_SHARE
    },
    Shape {
        name: "peak_limb_speed_share",
        limits: Limits::Fixed(&[50.0, 80.0]),
        ..BEST_SHARE
    },
    Shape {
        name: "momentum_change_spread",
        form: Form::VariesLess,
        limits: Limits::Fixed(&[]),
        ..BEST_SHARE
    },
    Shape {
        question: Question::R2,
        name: "survived",
        form: Form::Number(" of 100 episodes"),
        decimals: 0,
        limits: Limits::Fixed(&[95.0]),
        needed: "95 needed",
    },
    Shape {
        question: Question::R2,
        name: "train_steps_per_second",
        form: Form::Number(" steps per second"),
        decimals: 0,
        limits: Limits::Fixed(&[]),
        needed: "",
    },
    Shape {
        question: Question::R3,
        name: "helper_share",
        form: Form::Number(" %"),
        decimals: 1,
        limits: Limits::LimitValue,
        needed: "",
    },
    Shape {
        question: Question::R3,
        name: "falls_per_minute",
        form: Form::Number(" falls per minute"),
        decimals: 2,
        limits: Limits::Fixed(&[0.1]),
        needed: "at most 0.1",
    },
    Shape {
        question: Question::R3,
        name: FIXED_FALLS,
        form: Form::Number(" on the fixed scenes with shoves"),
        decimals: 0,
        limits: Limits::Fixed(&[0.0]),
        needed: "none allowed",
    },
    Shape {
        question: Question::R3,
        name: "joint_error",
        form: Form::Number(" cm"),
        decimals: 1,
        limits: Limits::Fixed(&[5.0]),
        needed: "below 5 cm needed",
    },
    Shape {
        question: Question::R3,
        name: "foot_sliding",
        form: Form::Number(" mm per step"),
        decimals: 0,
        limits: Limits::Fixed(&[20.0]),
        needed: "below 20 mm needed",
    },
    Shape {
        question: Question::R3,
        name: "scenes_looked_at",
        form: Form::Preference,
        decimals: 0,
        limits: Limits::Fixed(&[]),
        needed: "",
    },
    ON_TARGET,
    Shape {
        name: "strikes_on_time",
        limits: Limits::Fixed(&[90.0]),
        ..ON_TARGET
    },
    Shape {
        name: "peak_limb_speed_spread",
        form: Form::Number(" %"),
        decimals: 1,
        limits: Limits::Fixed(&[3.0, 12.0]),
        ..ON_TARGET
    },
];

/// A judged value of the report, ready to be written.
pub(super) struct Row {
    /// The measure of the table that it belongs to.
    pub entry: &'static Entry,
    /// The name of the value.
    pub name: &'static str,
    /// The value with its unit; none while nobody looked at the scenes.
    pub value: Option<String>,
    /// The limit of the measure, as the report has it.
    pub limit: String,
    /// The limit in the words of the parts.
    pub needed: String,
    /// The verdict of the report.
    pub verdict: Verdict,
}

impl Row {
    fn of(values: Values<'_>, shape: &Shape) -> Result<Self, CompareError> {
        let found = find(values, shape)?;
        let verdict = text_of(values, found, "verdict")?;
        let verdict = Verdict::from_text(verdict)
            .ok_or_else(|| unknown_text(values, found, "verdict", verdict))?;
        let mut needed = shape.needed.to_owned();
        if let Limits::LimitValue = shape.limits {
            let limit = number_of(values, found, "limit_value")?;
            let limit = numbers::text(limit, shape.decimals, &[found.value]);
            needed = format!("at most {limit} % needed");
        }
        Ok(Self {
            entry: entry(values, shape, found)?,
            name: shape.name,
            value: value(values, shape, found, verdict)?,
            limit: text_of(values, found, "limit")?.to_owned(),
            needed,
            verdict,
        })
    }

    /// The cells of the row in "Every measure".
    pub fn cells(&self) -> [String; 5] {
        let mut value = self.value.clone().unwrap_or_else(|| "–".to_owned());
        if self.name == FIXED_FALLS {
            // The words of the umbrella give only the rate that the row above is held to.
            value = format!("{value} ({})", self.needed);
        }
        [
            format!("{:?}", self.entry.question),
            self.entry.measure.to_owned(),
            value,
            self.limit.clone(),
            self.verdict.text().to_owned(),
        ]
    }
}

/// Every judged value of the report, in the order of the page. A report without R4 has no rows of
/// it; one that names R4 anywhere must have them all.
///
/// # Errors
/// One that is missing or there twice, and a condition that is missing or unknown.
pub(super) fn read(values: Values<'_>) -> Result<Vec<Row>, CompareError> {
    let has_r4 = values.has_question("R4");
    SHAPES
        .iter()
        .filter(|shape| has_r4 || shape.question != Question::R4)
        .map(|shape| Row::of(values, shape))
        .collect()
}

/// The best helper share without learning, as the page writes it everywhere.
pub(super) fn best_helper_share(values: Values<'_>) -> Result<String, CompareError> {
    let found = find(values, &BEST_SHARE)?;
    number(values, &BEST_SHARE, found, " %")
}

fn find<'a>(values: Values<'a>, shape: &Shape) -> Result<&'a Measure, CompareError> {
    let question = format!("{:?}", shape.question);
    one(values, shape.name, &[("question", &question)])
}

fn entry(
    values: Values<'_>,
    shape: &Shape,
    found: &Measure,
) -> Result<&'static Entry, CompareError> {
    let measure = text_of(values, found, "measure")?;
    table()
        .iter()
        .find(|entry| entry.question == shape.question && entry.measure == measure)
        .ok_or_else(|| unknown_text(values, found, "measure", measure))
}

fn value(
    values: Values<'_>,
    shape: &Shape,
    found: &Measure,
    verdict: Verdict,
) -> Result<Option<String>, CompareError> {
    match shape.form {
        Form::Number(unit) => number(values, shape, found, unit).map(Some),
        Form::VariesLess => varies_less(values, found.value).map(Some),
        Form::Preference if verdict == Verdict::Open => Ok(None),
        Form::Preference => preference(values, found).map(Some),
    }
}

fn number(
    values: Values<'_>,
    shape: &Shape,
    found: &Measure,
    unit: &str,
) -> Result<String, CompareError> {
    let text = match shape.limits {
        Limits::Fixed(limits) => numbers::text(found.value, shape.decimals, limits),
        Limits::LimitValue => {
            let limit = number_of(values, found, "limit_value")?;
            numbers::text(found.value, shape.decimals, &[limit])
        }
    };
    Ok(format!("{text}{unit}"))
}

/// The number of the one that is named stands first.
fn varies_less(values: Values<'_>, momentum: f64) -> Result<String, CompareError> {
    let peak = one(values, "peak_limb_speed_spread", &[("question", "R1")])?.value;
    // Its own limits count here too, so that it looks the same as in its own row.
    let [a, b, c, d] = SPREAD_LIMITS;
    let peak_text = numbers::text(peak, 1, &[a, b, c, d, momentum]);
    let momentum_text = numbers::text(momentum, 1, &[peak]);
    Ok(if peak < momentum {
        format!("peak speed ({peak_text} % against {momentum_text} %)")
    } else if momentum < peak {
        format!("change of momentum ({momentum_text} % against {peak_text} %)")
    } else {
        format!("both the same ({peak_text} %)")
    })
}

fn preference(values: Values<'_>, found: &Measure) -> Result<String, CompareError> {
    let answer = text_of(values, found, "answer")?;
    match Preference::from_text(answer) {
        Some(Preference::NoDifference) => Ok("Jann sees no difference".to_owned()),
        Some(side) => Ok(format!("Jann prefers {}", side.text())),
        None => Err(unknown_text(values, found, "answer", answer)),
    }
}
