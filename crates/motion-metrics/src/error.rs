//! The errors of the metrics, and of measuring files.

use std::error::Error;
use std::io;
use std::path::PathBuf;

use motion_formats::FormatError;

use crate::broken::BrokenAt;

/// What can go wrong when metrics are computed.
#[derive(Debug, thiserror::Error)]
pub enum MetricsError {
    /// An episode record is not valid or could not be read.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The episode holds a number that cannot be measured.
    #[error("the episode is broken at {at}")]
    Broken {
        /// Where the first such number is.
        at: BrokenAt,
    },
    /// The conditions of a point already have a name that a metric needs for itself.
    #[error("the condition `{name}` is reserved for the part of a value")]
    ReservedCondition {
        /// The name that is taken.
        name: String,
    },
    /// The body has no weight, so a force cannot be a share of it.
    #[error("the body has no weight: the gravity of the world is 0")]
    NoWeight,
    /// A pose of the reference cannot be compared with the body.
    #[error("the reference has a pose in step {step} that does not fit the body")]
    Reference {
        /// The step of the pose.
        step: u32,
    },
    /// A striker is the chest or the pelvis itself, so it has no limb and no shoulder.
    #[error("the striker `{part}` is the chest or the pelvis, so it has no limb")]
    StrikerWithoutLimb {
        /// The name of the part.
        part: String,
    },
    /// An attempt names a part that the body does not have or that is no striker.
    #[error("attempts[{attempt}].part: the body has no striker `{part}`")]
    AttemptPart {
        /// The index of the attempt.
        attempt: usize,
        /// The name it gives.
        part: String,
    },
    /// An attempt ends before it starts.
    #[error("attempts[{attempt}].last_step: must not be before first_step")]
    AttemptSteps {
        /// The index of the attempt.
        attempt: usize,
    },
    /// A number of a strike does not fit single precision, such as a momentum change of a limb
    /// that moves at about 1e38 m/s.
    #[error("a number of the strike of `{part}` in step {step} is not finite")]
    StrikeNotFinite {
        /// The name of the striker.
        part: String,
        /// The step of the strike.
        step: u32,
    },
}

/// Why scenes and episodes in files cannot be measured. Every message names the file, both files
/// or the scene, and says what is wrong.
///
/// An inner error is part of the message and not a [`source`](std::error::Error::source), so that
/// a program that prints the chain of causes does not say it twice.
#[derive(Debug, thiserror::Error)]
pub enum MeasureError {
    /// The list of scenes is empty.
    #[error("no scene is given")]
    NoScene,
    /// A folder given for its scenes has none.
    #[error("the folder `{}` holds no scene file (`*.scene.ron`)", folder.display())]
    FolderWithoutScene {
        /// The folder.
        folder: PathBuf,
    },
    /// A file or folder could not be read.
    #[error("cannot read `{}`: {error}", path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the operating system says.
        error: io::Error,
    },
    /// The name of a file in a folder is not valid Unicode, so no report could name it.
    #[error("the name of the file `{}` is not valid Unicode: rename it", path.display())]
    NameNotText {
        /// The file, as well as it can be shown.
        path: PathBuf,
    },
    /// A scene file is not valid.
    #[error("cannot read the scene file `{}`: {error}", path.display())]
    Scene {
        /// The scene file.
        path: PathBuf,
        /// What is wrong with it.
        error: FormatError,
    },
    /// Two scene files hold scenes with one name.
    #[error(
        "`{}` and `{}` both hold a scene called `{scene}`: every scene needs a name of its own",
        first.display(),
        second.display()
    )]
    SceneTwice {
        /// The name.
        scene: String,
        /// The file that came first.
        first: PathBuf,
        /// The file with the same name of a scene.
        second: PathBuf,
    },
    /// The name of a scene cannot name the episode file that is made of it, or is another
    /// scene's but for case.
    #[error(transparent)]
    SceneName(#[from] crate::SceneNameError),
    /// A scene has no episode.
    #[error("the folder `{}` holds no episode of the scene `{scene}`", folder.display())]
    SceneWithoutEpisode {
        /// The name of the scene.
        scene: String,
        /// The folder of the episodes.
        folder: PathBuf,
    },
    /// An episode file is not valid, or it is cut off.
    #[error("cannot read the episode `{file}`: {error}")]
    Episode {
        /// The name of the episode file.
        file: String,
        /// What is wrong with it.
        error: FormatError,
    },
    /// The metrics of an episode cannot be computed.
    #[error("cannot measure the episode `{file}`: {error}")]
    Metrics {
        /// The name of the episode file.
        file: String,
        /// What is wrong with it.
        error: MetricsError,
    },
    /// The conditions of an episode have a name that the values need for themselves.
    #[error("the episode `{file}` has a condition `{name}`: this name is reserved for the values")]
    ReservedCondition {
        /// The name of the episode file.
        file: String,
        /// The name of the condition.
        name: &'static str,
    },
    /// An episode ran another scene than the one in the scene file of that name.
    #[error(
        "the scene in the episode `{file}` differs from `{}` in {}: the scene file was edited \
         after the run, or a sweep changed more than the seed and the helper",
        scene_file.display(),
        quoted(keys)
    )]
    SceneChanged {
        /// The name of the episode file.
        file: String,
        /// The scene file.
        scene_file: PathBuf,
        /// The keys of the scene that differ.
        keys: Vec<&'static str>,
    },
    /// Two episodes with one scene and equal conditions are not runs of the same thing.
    #[error(
        "the episodes `{first}` and `{second}` have the same scene and conditions but differ in \
         {}: put what a sweep changes into the conditions, or measure them apart",
        quoted(keys)
    )]
    PointDiffers {
        /// The name of the first episode file of the point.
        first: String,
        /// The name of the episode file that differs.
        second: String,
        /// The keys of the header that differ.
        keys: Vec<&'static str>,
    },
    /// Two episodes have the same header.
    #[error(
        "the episodes `{first}` and `{second}` have the same header: one run would count twice"
    )]
    SameRun {
        /// The name of the episode file that came first.
        first: String,
        /// The name of the other one.
        second: String,
    },
    /// Two episodes ran with different physics settings.
    #[error(
        "the episodes `{first}` and `{second}` ran with different physics settings: {} differ",
        quoted(keys)
    )]
    PhysicsDiffer {
        /// The name of the first episode file.
        first: String,
        /// The name of the episode file that differs.
        second: String,
        /// The keys of the physics settings that differ.
        keys: Vec<&'static str>,
    },
    /// Two episodes were run by different commits.
    #[error(
        "the episodes `{first}` and `{second}` were run by different commits, {first_commit} and \
         {second_commit}: measure them apart"
    )]
    CommitsDiffer {
        /// The name of the first episode file.
        first: String,
        /// The commit that ran it.
        first_commit: String,
        /// The name of the episode file that differs.
        second: String,
        /// The commit that ran it.
        second_commit: String,
    },
    /// The reference of an episode could not be made, for example a clip is missing.
    #[error("cannot get the poses to compare the episode `{file}` with: {}", chain(error.as_ref()))]
    Reference {
        /// The name of the episode file.
        file: String,
        /// What went wrong, with its causes.
        error: SourceError,
    },
    /// The episode of a scene could not be made.
    #[error("cannot make the episode of the scene `{scene}`: {}", chain(error.as_ref()))]
    Played {
        /// The name of the scene.
        scene: String,
        /// What went wrong, with its causes.
        error: SourceError,
    },
    /// A strike report was asked for a body with a striker that has no limb.
    #[error(
        "the episode `{file}` can have no strike report: its striker `{part}` is the chest or the \
         pelvis, so it has no limb"
    )]
    NoReport {
        /// The name of the episode file.
        file: String,
        /// The name of the striker.
        part: String,
    },
}

/// An error of the caller of a measurement, with its causes.
pub type SourceError = Box<dyn Error + Send + Sync>;

/// `error` and all its causes, joined by `: `, as the message of an error that holds it.
fn chain(error: &(dyn Error + 'static)) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(inner) = cause {
        text.push_str(": ");
        text.push_str(&inner.to_string());
        cause = inner.source();
    }
    text
}

/// The keys in a message: `` `ground`, `steps` ``.
fn quoted(keys: &[&str]) -> String {
    let quoted: Vec<String> = keys.iter().map(|key| format!("`{key}`")).collect();
    quoted.join(", ")
}
