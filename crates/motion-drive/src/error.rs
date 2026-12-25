//! The error of the drive crate.

use std::path::PathBuf;

use motion_clips::ClipError;
use motion_formats::FormatError;
use motion_record::RecordError;
use motion_sim::SimError;

/// Why a stage or a track could not be made, or a scene could not be run.
///
/// A message does not repeat its cause, which is in the chain of
/// [`source`](std::error::Error::source): print the whole chain with `{:#}` of `anyhow`.
#[derive(Debug, thiserror::Error)]
pub enum DriveError {
    /// A scene file could not be read.
    #[error("the scene file {} cannot be read", path.display())]
    SceneRead {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// A scene file is not a valid scene.
    #[error("the scene file {} is not valid", path.display())]
    Scene {
        /// The file.
        path: PathBuf,
        /// The broken rules.
        source: FormatError,
    },
    /// The body a scene names is not there.
    #[error(
        "the body file {} is not there; run the command from the root of the repository",
        path.display()
    )]
    BodyMissing {
        /// The file.
        path: PathBuf,
    },
    /// A body file could not be read.
    #[error("the body file {} cannot be read", path.display())]
    BodyRead {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// A body file is not a valid body.
    #[error("the body file {} is not valid", path.display())]
    Body {
        /// The file.
        path: PathBuf,
        /// The broken rules.
        source: FormatError,
    },
    /// A scene does not fit its body, for example it shoves a part the body does not have.
    #[error("the scene `{scene}` does not fit its body")]
    SceneBody {
        /// The scene's name.
        scene: String,
        /// The broken rules.
        source: FormatError,
    },
    /// A shove names a part the body does not have.
    #[error("the scene `{scene}` shoves the part `{part}`, which its body does not have")]
    ShovedPart {
        /// The scene's name.
        scene: String,
        /// The part.
        part: String,
    },
    /// A clip file is not there.
    #[error(
        "the clip file {} is not there; run `motion fetch-clips` to fetch the clips",
        path.display()
    )]
    ClipMissing {
        /// The file.
        path: PathBuf,
    },
    /// A clip file could not be read.
    #[error("the clip file {} cannot be read", path.display())]
    ClipRead {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// A clip file is not a valid clip.
    #[error("the clip file {} is not valid", path.display())]
    ClipInvalid {
        /// The file.
        path: PathBuf,
        /// The broken rules.
        source: FormatError,
    },
    /// A clip was not made for the body of the scene.
    #[error("the clip file {} does not fit the body `{body}`", path.display())]
    ClipBody {
        /// The file.
        path: PathBuf,
        /// The body's name.
        body: String,
        /// What does not fit.
        source: ClipError,
    },
    /// A clip file is not the one an episode was run with.
    #[error(
        "the clip file {} is not the one of the episode: its sha256 is {found}, and the episode was \
         run with {expected}",
        path.display()
    )]
    ClipChanged {
        /// The file.
        path: PathBuf,
        /// The hash in the header of the episode.
        expected: String,
        /// The hash of the file.
        found: String,
    },
    /// The body has no pelvis.
    #[error("the body `{body}` has no pelvis")]
    NoPelvis {
        /// The body's name.
        body: String,
    },
    /// The clips of a scene cannot be placed.
    #[error("the clips of the scene `{scene}` cannot be placed")]
    Track {
        /// The scene's name.
        scene: String,
        /// What went wrong.
        source: ClipError,
    },
    /// A later clip is cyclic, so it has no end to blend back at.
    #[error("the clip `{file}` is cyclic; only the first clip of a scene may be")]
    LayerCyclic {
        /// The file, as the scene names it.
        file: String,
    },
    /// A later clip is too short for its two blends.
    #[error(
        "the clip `{file}` lasts {duration:.3} s and starts at {from:.3} s; a clip laid over another \
         has to play for at least {shortest} s"
    )]
    LayerShort {
        /// The file, as the scene names it.
        file: String,
        /// Where in the clip it starts, in s.
        from: f64,
        /// The duration of the clip, in s.
        duration: f64,
        /// The least time it has to play, in s.
        shortest: f64,
    },
    /// The simulation refused the scene, its settings or the controls of a step.
    #[error("the scene `{scene}` cannot be simulated")]
    Simulation {
        /// The scene's name.
        scene: String,
        /// What went wrong.
        source: SimError,
    },
    /// The header or a step of an episode breaks a rule of the format.
    #[error("the episode of the scene `{scene}` is not valid")]
    Episode {
        /// The scene's name.
        scene: String,
        /// The broken rules.
        source: FormatError,
    },
    /// The recorder of an episode failed.
    #[error("the episode of the scene `{scene}` cannot be recorded")]
    Recorder {
        /// The scene's name.
        scene: String,
        /// What went wrong.
        source: RecordError,
    },
    /// A sweep plan is not valid.
    #[error("the sweep plan is not valid: {}", problems.join("; "))]
    Plan {
        /// Every broken rule, each with the key it is about.
        problems: Vec<String>,
    },
}
