//! The layout `imitation`, version 1 (spec §5.3): what the policy reads and writes. All of it is what
//! every tracking task has.

use motion_formats::body::Body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::layout::Layout;

pub use crate::tracking::layout::CORRECTION_SPAN;
use crate::tracking::layout::{corrections, observations};

/// The name of the layout.
pub const LAYOUT_NAME: &str = "imitation";
/// The version of the layout.
pub const LAYOUT_VERSION: u32 = 1;

/// The layout of §5.3 for `body`: `corrections` has `low` and `high` of ±[`CORRECTION_SPAN`] on
/// every axis, uncut.
#[must_use]
pub fn layout(body: &Body) -> Layout {
    Layout {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: LAYOUT_NAME.to_owned(),
        layout_version: LAYOUT_VERSION,
        observations: observations(body),
        actions: vec![corrections(body)],
    }
}
