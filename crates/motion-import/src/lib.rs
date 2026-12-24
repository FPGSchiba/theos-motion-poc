//! Importing motion files into clips of the P01 format, and shaping and checking them.
//!
//! The crate reads bytes it is given; the file access and the downloads of `motion fetch-clips`
//! come from other modules. Every conversion uses `libm` for sine, cosine and the like, so a file
//! gives the same clip on every machine.

pub mod bvh;
pub mod licence;
pub mod list;
pub mod map;
pub mod play;
pub mod retarget;
mod ron_file;
pub mod shape;
pub mod table;

pub use bvh::{ImportError, ImportOptions, import};
pub use licence::{LicenceError, allowed};
pub use list::{ClipEntry, ClipList, ListError};
pub use map::{JointMap, MapError, PartMap};
pub use play::{JointExcess, PlayError, Report, StrikerSpeed, play};
pub use retarget::{JointDrop, RetargetError, Retargeted, retarget};
pub use ron_file::FileError;
pub use shape::{Play, ShapeError, cut, place};
pub use table::{LicenceTable, Row, TableError};
