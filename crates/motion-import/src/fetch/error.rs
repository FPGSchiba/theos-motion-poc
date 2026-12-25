//! Why a run could not start, and why a clip was not made.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use motion_formats::FormatError;

use crate::bvh::ImportError;
use crate::download::DownloadError;
use crate::licence::LicenceError;
use crate::list::ListError;
use crate::map::MapError;
use crate::play::PlayError;
use crate::retarget::RetargetError;
use crate::shape::ShapeError;
use crate::store::StoreError;
use crate::table::TableError;

/// Why no clip could be fetched at all.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// The list, the body or the table cannot be read.
    #[error("cannot read `{}`: {source}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: io::Error,
    },
    /// The clip list is refused.
    #[error("`{}`: {source}", path.display())]
    List {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        source: ListError,
    },
    /// The body file is refused.
    #[error("`{}`: {source}", path.display())]
    Body {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        source: FormatError,
    },
    /// The licence table is refused.
    #[error("`{}`: {source}", path.display())]
    Table {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        source: TableError,
    },
}

/// Why one clip was not made. Its files and rows are as they were.
#[derive(Debug, thiserror::Error)]
pub enum ClipFailure {
    /// The licence does not allow the use.
    #[error("{0}")]
    Licence(#[from] LicenceError),
    /// The BVH did not come. Clips of the same download share the error.
    #[error("{0}")]
    Download(#[from] Arc<DownloadError>),
    /// The joint map cannot be read.
    #[error("cannot read the joint map `{map}`: {source}")]
    MapRead {
        /// The path in the list.
        map: String,
        /// What the system said.
        source: io::Error,
    },
    /// The joint map is refused.
    #[error("the joint map `{map}`: {source}")]
    Map {
        /// The path in the list.
        map: String,
        /// What is wrong.
        source: MapError,
    },
    /// The BVH cannot be imported.
    #[error("the BVH `{file}`: {source}")]
    Import {
        /// The file below `data/` that it is, or would become.
        file: String,
        /// What is wrong.
        source: ImportError,
    },
    /// The clip cannot be cut or placed.
    #[error("{0}")]
    Shape(#[from] ShapeError),
    /// The clip does not go onto the body.
    #[error("{0}")]
    Retarget(#[from] RetargetError),
    /// The finished clip breaks a rule of the format or does not fit the body.
    #[error("the finished clip cannot be used: {0}")]
    Format(#[from] FormatError),
    /// The finished clip cannot be played.
    #[error("{0}")]
    Play(#[from] PlayError),
    /// The licence table changed during the run and cannot be used any more.
    #[error("the licence table: {0}")]
    Table(#[source] Box<FetchError>),
    /// A file in `data/` cannot be read or written.
    #[error("{0}")]
    Store(#[from] StoreError),
}
