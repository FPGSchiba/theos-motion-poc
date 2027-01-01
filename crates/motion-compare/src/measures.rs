//! The table of measures: every measure of the umbrella spec, §4, with its limit, and how it is
//! judged.
//!
//! The names and the limits are the words of the umbrella; a test finds each of them there. A new
//! measure is one entry in [`TABLE`] and the function that reads it in [`read`].

mod read;
mod rules;

use std::fmt;

use motion_formats::results::{Measure, Question};

use crate::error::CompareError;
use crate::inputs::Inputs;
use read::Reading;

/// What a measure says about its question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The best of the three grades of R1.
    Good,
    /// The middle one.
    InBetween,
    /// The worst one.
    Bad,
    /// The value keeps its limit.
    Pass,
    /// The value breaks its limit.
    Fail,
    /// There is no value yet.
    Open,
    /// The value has no limit.
    Recorded,
}

impl Verdict {
    const ALL: [Self; 7] = [
        Self::Good,
        Self::InBetween,
        Self::Bad,
        Self::Pass,
        Self::Fail,
        Self::Open,
        Self::Recorded,
    ];

    /// The verdict as the report writes it.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::InBetween => "in between",
            Self::Bad => "bad",
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Open => "open",
            Self::Recorded => "recorded",
        }
    }

    /// The verdict that the report writes as `text`.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|verdict| verdict.text() == text)
    }
}

/// The limit of a measure in the words of the umbrella.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// Three grades, as R1 has them.
    Grades {
        /// When the value is good.
        good: &'static str,
        /// When it is in between.
        between: &'static str,
        /// When it is bad.
        bad: &'static str,
    },
    /// What a value needs to pass.
    Pass(&'static str),
    /// No limit.
    Recorded(&'static str),
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Grades { good, between, bad } => {
                write!(f, "good: {good}; in between: {between}; bad: {bad}")
            }
            Self::Pass(words) | Self::Recorded(words) => f.write_str(words),
        }
    }
}

/// The parts of the question that the umbrella asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Learns to stand without a helper.
    Stands,
    /// Follows the clip.
    Follows,
    /// Survives shoves.
    Survives,
    /// Needs clearly less help than without learning.
    NeedsLessHelp,
    /// Looks better than without learning.
    LooksBetter,
}

impl Part {
    /// Every part, in the order of the answer.
    pub const ALL: [Self; 5] = [
        Self::Stands,
        Self::Follows,
        Self::Survives,
        Self::NeedsLessHelp,
        Self::LooksBetter,
    ];
}

/// One measure of the umbrella.
#[derive(Debug)]
pub struct Entry {
    /// The question it belongs to.
    pub question: Question,
    /// Its name in the umbrella.
    pub measure: &'static str,
    /// Its limit in the umbrella.
    pub limit: Limit,
    /// The part of the main question that it answers; none for R1, for R4, and for a measure
    /// without a limit.
    pub part: Option<Part>,
    read: fn(&Inputs) -> Result<Vec<Reading>, CompareError>,
}

impl Entry {
    /// Reads and judges the values of this measure alone. There are none for a measure of R4 when
    /// its file is not given.
    ///
    /// # Errors
    /// A value that is missing or there more than once, or one that proves nothing.
    pub fn judge(&'static self, inputs: &Inputs) -> Result<Vec<Judged>, CompareError> {
        let readings = (self.read)(inputs)?;
        Ok(readings
            .into_iter()
            .map(|reading| Judged {
                entry: self,
                value: reading.value,
                limit_value: reading.limit_value,
                verdict: reading.verdict,
            })
            .collect())
    }
}

/// Every measure of R1 to R4, in the order of the umbrella.
static TABLE: [Entry; 14] = [
    Entry {
        question: Question::R1,
        measure: "Helper share while walking on ±5 cm bumps, settings where the doll stays up and keeps pace",
        limit: Limit::Grades {
            good: "below 70 %",
            between: "70–90 %",
            bad: "above 90 % at every setting, or never stays up",
        },
        part: None,
        read: read::r1_helper_share,
    },
    Entry {
        question: Question::R1,
        measure: "Standard deviation of peak fist speed over 100 punches from different walk steps",
        limit: Limit::Grades {
            good: "3–12 %",
            between: "1–3 % or 12–20 %",
            bad: "below 1 % or above 20 %",
        },
        part: None,
        read: read::r1_peak_spread,
    },
    Entry {
        question: Question::R1,
        measure: "Peak fist speed against the clip's own",
        limit: Limit::Grades {
            good: "at least 80 %",
            between: "50–80 %",
            bad: "below 50 %",
        },
        part: None,
        read: read::r1_peak_share,
    },
    Entry {
        question: Question::R1,
        measure: "Which varies less: peak speed or change of momentum",
        limit: Limit::Recorded("recorded, no limit"),
        part: None,
        read: read::r1_momentum_spread,
    },
    Entry {
        question: Question::R2,
        measure: "shove episodes of 30 s without a helper",
        limit: Limit::Pass("Survives 95 of 100"),
        part: Some(Part::Stands),
        read: read::r2_survived,
    },
    Entry {
        question: Question::R2,
        measure: "Throughput in steps per second",
        limit: Limit::Recorded("recorded"),
        part: None,
        read: read::r2_throughput,
    },
    Entry {
        question: Question::R3,
        measure: "Helper share on bumps",
        limit: Limit::Pass("at most half of the best R1 setting that stayed up"),
        part: Some(Part::NeedsLessHelp),
        read: read::r3_helper_share,
    },
    Entry {
        question: Question::R3,
        measure: "Falls",
        limit: Limit::Pass("at most 1 per 10 simulated minutes, shoves every 3–8 s"),
        part: Some(Part::Survives),
        read: read::r3_falls,
    },
    Entry {
        question: Question::R3,
        measure: "Mean joint position error to the clip",
        limit: Limit::Pass("below 5 cm (published trackers report 3–5 cm)"),
        part: Some(Part::Follows),
        read: read::r3_joint_error,
    },
    Entry {
        question: Question::R3,
        measure: "Planted foot sliding",
        limit: Limit::Pass("below 20 mm per step (people notice less than 21 mm)"),
        part: Some(Part::Follows),
        read: read::r3_foot_sliding,
    },
    Entry {
        question: Question::R3,
        measure: "Jann looks at the ten fixed scenes, P08 next to P10",
        limit: Limit::Pass("prefers P10"),
        part: Some(Part::LooksBetter),
        read: read::r3_preference,
    },
    Entry {
        question: Question::R4,
        measure: "strikes within 0.2 m of the target",
        limit: Limit::Pass("99 of 100"),
        part: None,
        read: read::r4_on_target,
    },
    Entry {
        question: Question::R4,
        measure: "speed peak within ±17 ms of the due time",
        limit: Limit::Pass("90 of 100"),
        part: None,
        read: read::r4_on_time,
    },
    Entry {
        question: Question::R4,
        measure: "standard deviation of peak fist speed",
        limit: Limit::Pass("3–12 %"),
        part: None,
        read: read::r4_peak_spread,
    },
];

/// Every measure, in the order of the umbrella.
#[must_use]
pub fn table() -> &'static [Entry] {
    &TABLE
}

/// One judged value.
#[derive(Debug, Clone)]
pub struct Judged {
    /// The measure it belongs to.
    pub entry: &'static Entry,
    /// The value as the file has it.
    pub value: Measure,
    /// The number of the limit when it comes from a file: only for the helper share of R3.
    pub limit_value: Option<f64>,
    /// What the value says.
    pub verdict: Verdict,
}

/// Judges every measure, in the order of the table. A measure may give two rows: the falls of R3
/// are a rate and a count. Without a file of R4 its measures give none.
///
/// # Errors
/// A value that is missing or there more than once, one that proves nothing, and an R1 without a
/// usable setting, since R3 then has no limit for its helper share.
pub fn judge(inputs: &Inputs) -> Result<Vec<Judged>, CompareError> {
    // First, since such an R1 also lacks the values of its best setting, and a message about one
    // of those would hide the reason.
    read::best_helper_share(inputs)?;
    let mut rows = Vec::new();
    for entry in table() {
        rows.extend(entry.judge(inputs)?);
    }
    Ok(rows)
}

/// The verdict of several: fail when one fails, else open when one is open, else pass. Of none at
/// all it is open, since nothing was measured.
///
/// This is for measures that pass or fail. The grades of R1 say "how far" and never fail a whole.
pub fn verdict_of(verdicts: impl IntoIterator<Item = Verdict>) -> Verdict {
    let mut whole = None;
    for verdict in verdicts {
        match verdict {
            Verdict::Fail => return Verdict::Fail,
            Verdict::Open => whole = Some(Verdict::Open),
            _ => whole = whole.or(Some(Verdict::Pass)),
        }
    }
    whole.unwrap_or(Verdict::Open)
}
