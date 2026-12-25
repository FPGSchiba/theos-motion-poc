//! Starting the viewer through `uvx`, in the version of the SDK (§4.3, §7).

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use crate::error::ViewerError;

/// The version of the viewer: the one of the SDK that writes the recordings.
pub const RERUN_VERSION: &str = "0.47.0";

/// The program of uv that runs a Python package without installing it.
const UVX: &str = "uvx";

/// The command that opens the recording `rrd` in the viewer. The path is an argument of its own and
/// goes through no shell.
#[must_use]
pub fn viewer_command(rrd: &Path) -> Command {
    command(UVX.as_ref(), rrd)
}

/// Opens the recording `rrd` in the viewer and waits until it is closed.
///
/// When a viewer is already open, rerun hands the recording to it and returns at once; everything
/// is sent before it returns, so `rrd` may be removed then.
///
/// # Errors
/// [`ViewerError::NoUvx`] when `uvx` is not installed, [`ViewerError::ViewerNotStarted`] when it
/// cannot be started, and [`ViewerError::ViewerFailed`] when the viewer ends with an error.
pub fn open_viewer(rrd: &Path) -> Result<(), ViewerError> {
    open_with(UVX.as_ref(), rrd)
}

fn command(program: &OsStr, rrd: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .arg("--from")
        .arg(format!("rerun-sdk=={RERUN_VERSION}"))
        .arg("rerun")
        .arg(rrd);
    command
}

fn open_with(program: &OsStr, rrd: &Path) -> Result<(), ViewerError> {
    let status = command(program, rrd)
        .status()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => ViewerError::NoUvx,
            _ => ViewerError::ViewerNotStarted(error),
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(ViewerError::ViewerFailed { status })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_does_not_exist_is_named_with_the_way_out() {
        let error =
            open_with("motion-no-such-program".as_ref(), Path::new("x.rrd")).expect_err("missing");
        assert!(matches!(error, ViewerError::NoUvx));
        let text = error.to_string();
        for needed in ["uv", "https://docs.astral.sh/uv/", "--save"] {
            assert!(text.contains(needed), "{text}");
        }
    }

    /// This test binary stands in for the viewer: it does not know `--from` and fails.
    #[test]
    fn a_viewer_that_ends_with_an_error_is_an_error() {
        let program = std::env::current_exe().expect("this test binary");
        let error = open_with(program.as_os_str(), Path::new("x.rrd")).expect_err("a failure");
        assert!(
            matches!(&error, ViewerError::ViewerFailed { status } if !status.success()),
            "{error:?}"
        );
    }
}
