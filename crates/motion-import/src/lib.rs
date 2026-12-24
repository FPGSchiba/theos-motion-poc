//! Importing motion files into clips of the P01 format, and shaping and checking them.
//!
//! [`fetch`] is the whole run of `motion fetch-clips`; only it and its helpers [`download`] and
//! `store` touch the network and the disk. The other modules work on bytes and
//! values. Every conversion uses `libm` for sine, cosine and the like, so a file gives the same
//! clip on every machine.

pub mod bvh;
pub mod download;
pub mod fetch;
pub mod licence;
mod lines;
pub mod list;
pub mod map;
pub mod play;
pub mod retarget;
mod ron_file;
pub mod shape;
mod store;
pub mod table;

pub use bvh::{ImportError, ImportOptions, import};
pub use download::DownloadError;
pub use fetch::{ClipFailure, FetchError, FetchPaths, Fetched, Outcome, Summary, fetch_clips};
pub use licence::{LicenceError, allowed};
pub use list::{ClipEntry, ClipList, ListError};
pub use map::{JointMap, MapError, PartMap};
pub use play::{JointExcess, PlayError, Report, StrikerSpeed, play};
pub use retarget::{JointDrop, RetargetError, Retargeted, retarget};
pub use ron_file::FileError;
pub use shape::{Play, ShapeError, cut, place};
pub use store::StoreError;
pub use table::{LicenceTable, Row, TableError};
