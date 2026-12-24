//! The export of layouts to `layouts/`: the way a layout change is forced to get a new version.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::{Layout, load, save};
use crate::error::FormatError;

/// Why a layout could not be checked against its export or exported.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// There is no file of this name and version in the folder.
    #[error("{} is not exported yet", path.display())]
    Missing {
        /// The file that should exist.
        path: PathBuf,
    },
    /// The file of this name and version holds another layout.
    #[error(
        "{} holds another layout: raise `layout_version` and export again",
        path.display()
    )]
    Differs {
        /// The exported file that differs.
        path: PathBuf,
    },
    /// The layout or the exported file breaks a rule of the format.
    #[error("{}: {source}", path.display())]
    Format {
        /// The exported file, or the folder when the layout itself is invalid.
        path: PathBuf,
        /// What is wrong.
        source: FormatError,
    },
    /// The folder or file could not be read or written.
    #[error("{}: input or output failed: {source}", path.display())]
    Io {
        /// What was being read or written.
        path: PathBuf,
        /// What the system said.
        source: io::Error,
    },
}

/// Checks that `folder` holds the layout's file, `<name>.v<layout_version>.json`, with the same
/// content in every key.
///
/// # Errors
/// [`ExportError::Missing`] when there is no such file, [`ExportError::Differs`] when it holds
/// another layout, [`ExportError::Format`] for an invalid layout or file and [`ExportError::Io`]
/// for anything else.
pub fn check_exported(layout: &Layout, folder: &Path) -> Result<(), ExportError> {
    crate::layout::validate(layout).map_err(|source| ExportError::Format {
        path: folder.to_path_buf(),
        source,
    })?;
    let path = folder.join(layout.file_name());
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(ExportError::Missing { path });
        }
        Err(source) => return Err(ExportError::Io { path, source }),
    };
    match load(&text) {
        Ok(exported) if exported == *layout => Ok(()),
        Ok(_) => Err(ExportError::Differs { path }),
        Err(source) => Err(ExportError::Format { path, source }),
    }
}

/// Writes the layout to `folder` as `<name>.v<layout_version>.json` and returns the path. The
/// folder is created. A file of the same content is left alone; one with other content is never
/// overwritten.
///
/// A file that cannot be written completely is removed again, so no half-written export is left.
///
/// # Errors
/// As [`check_exported`], except [`ExportError::Missing`], which is the case that writes.
pub fn export(layout: &Layout, folder: &Path) -> Result<PathBuf, ExportError> {
    match check_exported(layout, folder) {
        Ok(()) => Ok(folder.join(layout.file_name())),
        Err(ExportError::Missing { path }) => write_new(layout, folder, path),
        Err(other) => Err(other),
    }
}

fn write_new(layout: &Layout, folder: &Path, path: PathBuf) -> Result<PathBuf, ExportError> {
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| ExportError::Io { path, source }
    };
    let text = save(layout).map_err(|source| ExportError::Format {
        path: folder.to_path_buf(),
        source,
    })?;
    fs::create_dir_all(folder).map_err(io_error(folder))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(io_error(&path))?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(source) = written {
        // Best effort: a failed clean-up changes nothing about the error to report.
        let _ = fs::remove_file(&path);
        return Err(ExportError::Io { path, source });
    }
    Ok(path)
}
