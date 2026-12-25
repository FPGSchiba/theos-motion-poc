//! One episode whose header is known: its steps are still in a file or already in memory, and the
//! rest of the measuring does not tell which.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use motion_formats::episode::{EpisodeReader, Header};
use motion_formats::strike::Strikes;

use super::points::{RESERVED, Run};
use super::scenes::{SceneFile, differences};
use super::{EPISODE_ENDING, open};
use crate::episode::Episode;
use crate::error::{MeasureError, MetricsError};
use crate::joint_error::Reference;
use crate::strikes::{DETECTION, check_strikers, report};
use crate::totals::{Input, StrikeMode, Totals};

/// An episode of which the header is known.
#[derive(Debug)]
pub(super) struct EpisodeFile {
    name: String,
    steps: Steps,
}

/// Where the steps of an episode are.
#[derive(Debug)]
enum Steps {
    /// In a file of which only the header is read.
    File(Box<EpisodeReader<BufReader<File>>>),
    /// Already read or made.
    Memory(Box<Episode>),
}

/// What an episode gave, once it was read and dropped.
#[derive(Debug)]
pub(super) struct Read {
    pub run: Run,
    pub totals: Totals,
    /// The strike report and its file name, when it was asked for and the episode is not broken.
    pub report: Option<(String, Strikes)>,
}

impl EpisodeFile {
    /// Opens the file `name` at `path` and reads its header.
    pub fn open(name: String, path: &Path) -> Result<Self, MeasureError> {
        match EpisodeReader::new(open(path)?) {
            Ok(reader) => Ok(Self {
                name,
                steps: Steps::File(Box::new(reader)),
            }),
            Err(error) => Err(MeasureError::Episode { file: name, error }),
        }
    }

    /// An episode that is in memory, as if it were the file `name`.
    pub fn of_memory(name: String, episode: Episode) -> Self {
        Self {
            name,
            steps: Steps::Memory(Box::new(episode)),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn header(&self) -> &Header {
        match &self.steps {
            Steps::File(reader) => reader.header(),
            Steps::Memory(episode) => episode.header(),
        }
    }

    /// Checks that the conditions leave the reserved names free, and that the episode ran the
    /// scene of `file`.
    pub fn check(&self, file: &SceneFile) -> Result<(), MeasureError> {
        let header = self.header();
        let is_taken = |name: &str| {
            let conditions = header.conditions.as_ref();
            conditions.is_some_and(|c| c.get(name).is_some())
        };
        if let Some(name) = RESERVED.into_iter().find(|name| is_taken(name)) {
            return Err(MeasureError::ReservedCondition {
                file: self.name.clone(),
                name,
            });
        }
        let keys = differences(&header.scene, &file.scene);
        if !keys.is_empty() {
            return Err(MeasureError::SceneChanged {
                file: self.name.clone(),
                scene_file: file.path.clone(),
                keys,
            });
        }
        Ok(())
    }

    /// The name of a striker of the body that has no limb, if there is one. It is an error when
    /// `reports` are asked for.
    pub fn striker_without_limb(&self, reports: bool) -> Result<Option<String>, MeasureError> {
        match check_strikers(&self.header().body) {
            Ok(()) => Ok(None),
            Err(MetricsError::StrikerWithoutLimb { part }) if reports => {
                Err(MeasureError::NoReport {
                    file: self.name.clone(),
                    part,
                })
            }
            Err(MetricsError::StrikerWithoutLimb { part }) => Ok(Some(part)),
            Err(error) => Err(unmeasurable(&self.name, error)),
        }
    }

    /// Reads the steps and measures them against `reference`, with the strikes when `strikes` is
    /// set and with a strike report when `reports` is.
    pub fn read(
        self,
        strikes: bool,
        reports: bool,
        reference: Option<&Reference>,
    ) -> Result<Read, MeasureError> {
        let Self { name, steps } = self;
        let episode = match steps {
            Steps::File(reader) => match Episode::read(*reader) {
                Ok(episode) => episode,
                Err(error) => return Err(MeasureError::Episode { file: name, error }),
            },
            Steps::Memory(episode) => *episode,
        };
        let input = Input {
            episode: &episode,
            strikes: if strikes {
                StrikeMode::Search
            } else {
                StrikeMode::Skip
            },
            reference,
        };
        let totals = Totals::of(&input).map_err(|error| unmeasurable(&name, error))?;
        let report = if reports {
            report_of(&episode, &name)?
        } else {
            None
        };
        Ok(Read {
            totals,
            report,
            run: Run {
                header: episode.header().clone(),
                file: name,
            },
        })
    }
}

/// The strike report of the episode in the file `name`, with its own file name; none for a broken
/// episode.
fn report_of(episode: &Episode, name: &str) -> Result<Option<(String, Strikes)>, MeasureError> {
    match report(episode, name, &DETECTION, None) {
        Ok(strikes) => {
            let stem = name.strip_suffix(EPISODE_ENDING).unwrap_or(name);
            Ok(Some((format!("{stem}.strikes.json"), strikes)))
        }
        Err(MetricsError::Broken { .. }) => Ok(None),
        Err(error) => Err(unmeasurable(name, error)),
    }
}

fn unmeasurable(file: &str, error: MetricsError) -> MeasureError {
    MeasureError::Metrics {
        file: file.to_owned(),
        error,
    }
}
