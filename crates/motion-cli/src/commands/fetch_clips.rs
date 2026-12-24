//! `motion fetch-clips`: arguments and output. The work is in `motion_import::fetch`.

use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;

use anyhow::{Context, bail};
use motion_import::{FetchError, FetchPaths, Fetched, Outcome, Report, Summary, fetch_clips};

/// Drops and excesses below this, in degrees, would be printed as 0.0 and are left out.
const PRINTED_DEGREES: f64 = 0.05;

/// The arguments of `motion fetch-clips`; its help text is at the enum `Command`.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The clip list.
    #[arg(long, value_name = "FILE", default_value = "clips/clips.ron")]
    list: PathBuf,
    /// The folder of the motion data; it holds `LICENSES.md`.
    #[arg(long, value_name = "FOLDER", default_value = "data")]
    data: PathBuf,
}

/// Fetches the clips and prints what became of each.
///
/// # Errors
/// The run could not start, the report could not be written, or a clip failed.
pub fn run(args: Args) -> anyhow::Result<()> {
    let paths = FetchPaths {
        // The current folder: paths are joined to it as they are in the list.
        root: PathBuf::new(),
        list: args.list,
        data: args.data,
    };
    let summary = fetch_clips(&paths).map_err(|error| explain(error, &paths))?;
    let mut out = io::stdout().lock();
    out.write_all(text(&summary).as_bytes())
        .and_then(|()| out.flush())
        .context("cannot write the report")?;
    let failed = summary.clips.iter().filter(|c| c.result.is_err()).count();
    if failed > 0 {
        bail!("{failed} of {} clips failed", summary.clips.len());
    }
    Ok(())
}

/// The error of a run that could not start; a list that is not there most often means that the
/// command runs in the wrong folder.
fn explain(error: FetchError, paths: &FetchPaths) -> anyhow::Error {
    let no_list = matches!(&error, FetchError::Read { path, source }
        if *path == paths.list && source.kind() == ErrorKind::NotFound);
    let error = anyhow::Error::new(error);
    if no_list {
        error.context("there is no clip list; check `--list`, or run the command from the root of the repository")
    } else {
        error
    }
}

/// The report: a few lines per clip, in the order of the list.
fn text(summary: &Summary) -> String {
    summary.clips.iter().map(outcome).collect()
}

fn outcome(Outcome { name, result }: &Outcome) -> String {
    match result {
        Ok(fetched) => format!("{name}: {}", made(fetched)),
        Err(failure) => format!("{name}: FAILED: {failure}\n"),
    }
}

fn made(fetched: &Fetched) -> String {
    let Report {
        beyond_limits,
        foot_low,
        foot_high,
        strikers,
        ..
    } = &fetched.report;
    let bvh = if fetched.downloaded {
        "downloaded"
    } else {
        "no download needed"
    };
    let files = if fetched.written {
        "written"
    } else {
        "unchanged"
    };
    let dropped = degrees(
        fetched
            .dropped
            .iter()
            .map(|d| (d.joint.as_str(), d.degrees)),
    );
    let beyond = degrees(beyond_limits.iter().map(|e| (e.joint.as_str(), e.degrees)));
    let speeds: Vec<String> = strikers
        .iter()
        .map(|striker| format!("{} {:.2} m/s", striker.part, striker.speed))
        .collect();
    format!(
        "{bvh}, files {files}
  dropped by the joints' axes: {dropped}
  beyond the joint limits: {beyond}
  lowest point of the lower foot: {:.1} cm to {:.1} cm
  peak speed at 60 steps/s: {}
",
        foot_low * 100.0,
        foot_high * 100.0,
        speeds.join(", ")
    )
}

/// `<joint> <degrees>°` for every joint with something to print, or `nothing`.
fn degrees<'a>(joints: impl Iterator<Item = (&'a str, f64)>) -> String {
    let printed: Vec<String> = joints
        .filter(|(_, degrees)| *degrees >= PRINTED_DEGREES)
        .map(|(joint, degrees)| format!("{joint} {degrees:.1}°"))
        .collect();
    if printed.is_empty() {
        "nothing".to_owned()
    } else {
        printed.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use motion_import::{ClipFailure, JointDrop, JointExcess, LicenceError, StrikerSpeed};

    use super::*;

    fn fetched(downloaded: bool, written: bool) -> Fetched {
        let drop = |joint: &str, degrees| JointDrop {
            joint: joint.to_owned(),
            degrees,
        };
        Fetched {
            downloaded,
            written,
            dropped: vec![
                drop("spine", 0.01),
                drop("left_elbow", 27.34),
                drop("right_wrist", 5.0),
            ],
            report: Report {
                beyond_limits: vec![JointExcess {
                    joint: "left_knee".to_owned(),
                    degrees: 1.26,
                }],
                foot_low: -0.043,
                foot_high: 0.0071,
                strikers: vec![
                    StrikerSpeed {
                        part: "left_hand".to_owned(),
                        speed: 1.966,
                    },
                    StrikerSpeed {
                        part: "right_hand".to_owned(),
                        speed: 7.5,
                    },
                ],
                steps: 74,
            },
        }
    }

    fn made(name: &str, fetched: Fetched) -> Outcome {
        Outcome {
            name: name.to_owned(),
            result: Ok(fetched),
        }
    }

    // AC: MP-03.4
    #[test]
    fn the_report_has_every_number_of_a_clip_and_the_reason_of_a_failure() {
        let failed = Outcome {
            name: "kick".to_owned(),
            result: Err(ClipFailure::Licence(LicenceError::NonCommercial)),
        };
        let summary = Summary {
            clips: vec![made("walk", fetched(true, true)), failed],
        };
        let expected = "\
walk: downloaded, files written
  dropped by the joints' axes: left_elbow 27.3°, right_wrist 5.0°
  beyond the joint limits: left_knee 1.3°
  lowest point of the lower foot: -4.3 cm to 0.7 cm
  peak speed at 60 steps/s: left_hand 1.97 m/s, right_hand 7.50 m/s
kick: FAILED: the licence is non-commercial (NC); only clips that allow commercial use may be used
";
        assert_eq!(text(&summary), expected);
    }

    // AC: MP-03.4
    #[test]
    fn the_report_says_where_the_bvh_came_from_and_whether_files_changed() {
        let line = |downloaded, written| {
            let summary = Summary {
                clips: vec![made("walk", fetched(downloaded, written))],
            };
            text(&summary).lines().next().map(str::to_owned)
        };
        let is = |expected: &str| Some(format!("walk: {expected}"));
        assert_eq!(line(true, true), is("downloaded, files written"));
        assert_eq!(line(true, false), is("downloaded, files unchanged"));
        assert_eq!(line(false, true), is("no download needed, files written"));
        assert_eq!(
            line(false, false),
            is("no download needed, files unchanged")
        );
    }

    // AC: MP-03.4
    #[test]
    fn nothing_dropped_and_nothing_beyond_a_limit_is_said_so() {
        let clip = fetched(false, false);
        let clip = Fetched {
            dropped: Vec::new(),
            report: Report {
                beyond_limits: Vec::new(),
                ..clip.report
            },
            ..clip
        };
        let text = text(&Summary {
            clips: vec![made("walk", clip)],
        });
        assert!(
            text.contains("dropped by the joints' axes: nothing\n"),
            "{text}"
        );
        assert!(
            text.contains("beyond the joint limits: nothing\n"),
            "{text}"
        );
    }
}
