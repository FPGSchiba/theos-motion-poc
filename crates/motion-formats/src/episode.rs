//! The episode format (`*.episode.msgpack`): one episode as a stream of `MessagePack` records, a
//! header, a record per physics step and an end. See `docs/contracts/episode.md`.
//!
//! [`EpisodeWriter`] appends the steps while the episode runs and [`EpisodeReader`] returns them one
//! by one. Both check every record by the same rules, so a stream the writer accepts is one the
//! reader reads back, every float with the bits it was written with.

mod check;
mod reader;
mod records;
mod writer;

use crate::envelope::Format;

pub use reader::EpisodeReader;
pub use records::{
    ClipHash, Contact, ContactOther, End, EndReason, Header, HelperWrench, PartState, Step, Target,
};
pub use writer::EpisodeWriter;

impl Format for Header {
    const NAME: &'static str = "episode";
    const VERSION: u32 = 1;
    const TYPE_NAME: &'static str = "Header";
}
