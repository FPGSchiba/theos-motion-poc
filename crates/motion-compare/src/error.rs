//! Why results files cannot be compared.

use motion_formats::results::Question;

/// Why results files cannot be compared. Every message names the file and the value or key.
#[derive(Debug, thiserror::Error)]
pub enum CompareError {
    /// A file answers another question than the one it is given for.
    #[error("{file}: `question` is {}, not {needed:?}", question_text(*.found))]
    Question {
        /// The file.
        file: String,
        /// The question it answers, if any.
        found: Option<Question>,
        /// The question it is given for.
        needed: Question,
    },
    /// A file has no physics settings.
    #[error("{file}: `physics` holds no settings: {reason}")]
    NoPhysics {
        /// The file.
        file: String,
        /// The reason that the file gives.
        reason: String,
    },
    /// A file was made with other physics settings.
    #[error("{file}: `physics` differs from that of {other} in {}", .keys.join(", "))]
    Physics {
        /// The file.
        file: String,
        /// The file it is compared with.
        other: String,
        /// The keys that differ.
        keys: Vec<&'static str>,
    },
    /// A value that is needed is not in the file.
    #[error("{file}: {value} is missing")]
    Missing {
        /// The file.
        file: String,
        /// The name of the value and its point.
        value: String,
    },
    /// More than one value fits, so none can be chosen.
    #[error("{file}: {value} is there more than once")]
    Doubled {
        /// The file.
        file: String,
        /// The name of the value and its point.
        value: String,
    },
    /// R3 was measured against another R1.
    #[error(
        "{file}: `r1_best_helper_share` is {found}, but `best_helper_share` of {r1_file} is {share}"
    )]
    OtherBaseline {
        /// The file of R3.
        file: String,
        /// The share that it names.
        found: f64,
        /// The file of R1.
        r1_file: String,
        /// The share of that file.
        share: f64,
    },
    /// A judged group has broken episodes, whose numbers prove nothing.
    #[error("{file}: {value} is {count}; a group with a broken episode is not judged")]
    Broken {
        /// The file.
        file: String,
        /// The name of the count and its point.
        value: String,
        /// How many are broken.
        count: f64,
    },
    /// R2 was measured over another number of episodes than its limit is for.
    #[error("{file}: `episodes` is {found}, but the limit is for {needed}")]
    Episodes {
        /// The file.
        file: String,
        /// How many there are.
        found: f64,
        /// How many the limit is for.
        needed: f64,
    },
    /// No setting of R1 is usable, so half of its best helper share does not exist.
    #[error(
        "{file}: `usable_settings` is 0: R1 is bad, and there is no limit for the helper share of R3"
    )]
    NoUsableSetting {
        /// The file of R1.
        file: String,
    },
}

fn question_text(question: Option<Question>) -> String {
    question.map_or_else(|| "missing".to_owned(), |question| format!("{question:?}"))
}
