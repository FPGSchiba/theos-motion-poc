//! Why results files and recordings cannot be compared.

use motion_formats::results::Question;
use motion_metrics::{BrokenAt, MetricsError};

/// Why results files and recordings cannot be compared. Every message names the file and the value
/// or key.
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
    /// R4 was measured over another number of strikes than its limits are for.
    #[error("{file}: `strikes_due` is {found}, but the limits are for {needed}")]
    Strikes {
        /// The file.
        file: String,
        /// How many there are.
        found: f64,
        /// How many the limits are for.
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
    /// A condition of a value is missing, or a number where a text is needed or the reverse.
    #[error("{file}: {value} has no {kind} as `{condition}`")]
    NoCondition {
        /// The file.
        file: String,
        /// The name of the value and its point.
        value: String,
        /// The name of the condition.
        condition: &'static str,
        /// What it must be: a text or a number.
        kind: &'static str,
    },
    /// A condition of a value has a text that means nothing there.
    #[error("{file}: {value} has `{found}` as `{condition}`, which is not known")]
    UnknownText {
        /// The file.
        file: String,
        /// The name of the value and its point.
        value: String,
        /// The name of the condition.
        condition: &'static str,
        /// The text that it has.
        found: String,
    },
    /// The answer of a report is not the one that its rows give.
    #[error("{file}: `answer` is `{found}`, but its rows of R2 and R3 give `{needed}`")]
    Contradiction {
        /// The report.
        file: String,
        /// The answer that it has.
        found: String,
        /// The answer that follows from its rows.
        needed: &'static str,
    },
    /// A recording is of another scene than the one it is given for.
    #[error("{file}: `scene.name` is `{found}`, not `{needed}`")]
    OtherScene {
        /// The recording.
        file: String,
        /// The scene that it holds.
        found: String,
        /// The scene that it is given for.
        needed: String,
    },
    /// A recording of P08 was made under another setting than the scenes of R1.
    #[error("{file}: `conditions` are {found}, but {r1_file} lists the scene under {setting}")]
    OtherSetting {
        /// The recording.
        file: String,
        /// The conditions that it has.
        found: String,
        /// The file of R1.
        r1_file: String,
        /// The setting of that file.
        setting: String,
    },
    /// A recording of P10 was made by another policy than the one of R3.
    #[error("{file}: `controller` is `{found}`, but {r3_file} is of `{needed}`")]
    OtherPolicy {
        /// The recording.
        file: String,
        /// The controller that it names.
        found: String,
        /// The file of R3.
        r3_file: String,
        /// The controller that this file asks for.
        needed: String,
    },
    /// The two recordings of a scene do not show the same thing.
    #[error("{file}: `{}` differs from {other}; only the helper may", .keys.join("`, `"))]
    PairDiffers {
        /// The recording of P10.
        file: String,
        /// The recording of P08.
        other: String,
        /// The keys of the header that differ.
        keys: Vec<&'static str>,
    },
    /// A recording holds a number that cannot be measured.
    #[error("{file}: the recording is broken at {at}")]
    BrokenRecording {
        /// The recording.
        file: String,
        /// Where the first such number is.
        at: BrokenAt,
    },
    /// A recording cannot be measured.
    #[error("{file}: the recording cannot be measured: {error}")]
    NotMeasured {
        /// The recording.
        file: String,
        /// What is wrong with it.
        error: MetricsError,
    },
    /// A recording gives another value than the results.
    #[error(
        "{file}: {value} is {} when measured again, but {} in {results_file}",
        number_text(*.found),
        number_text(*.listed)
    )]
    OtherValue {
        /// The recording.
        file: String,
        /// The name of the value and its point.
        value: String,
        /// The value of the recording, if it gives one.
        found: Option<f64>,
        /// The results file.
        results_file: String,
        /// The value of that file, if it has one.
        listed: Option<f64>,
    },
    /// A judgement names a scene that is none of the ten.
    #[error("{file}: `prefers_p10` has the scene `{scene}`, which is no fixed scene")]
    UnknownScene {
        /// The file of the judgement.
        file: String,
        /// The scene.
        scene: String,
    },
    /// An answer is none of the three, or does not fit its number.
    #[error(
        "{file}: {value} is {number}, which does not fit its answer: `P10` is 1, `P08` and \
         `no difference` are 0, and there is no other"
    )]
    Answer {
        /// The file of the judgement.
        file: String,
        /// The name of the value and its point, the answer included.
        value: String,
        /// The number.
        number: f64,
    },
    /// A judgement names a scene of which no pair of recordings was given.
    #[error("{file}: the scene `{scene}` has no pair of recordings to be checked against")]
    NoPair {
        /// The file of the judgement.
        file: String,
        /// The scene.
        scene: &'static str,
    },
    /// A judgement was made of another recording.
    #[error("{file}: `{key}` of the scene `{scene}` is not the hash of the recording of {side}")]
    OtherRecording {
        /// The file of the judgement.
        file: String,
        /// The scene.
        scene: &'static str,
        /// The side.
        side: &'static str,
        /// The condition that holds the hash.
        key: &'static str,
    },
}

fn number_text(number: Option<f64>) -> String {
    number.map_or_else(|| "missing".to_owned(), |number| number.to_string())
}

fn question_text(question: Option<Question>) -> String {
    question.map_or_else(|| "missing".to_owned(), |question| format!("{question:?}"))
}
