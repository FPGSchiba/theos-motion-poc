//! The layout `strike`, version 1 (P12 spec, §5.3): what every tracking task has, and then what the
//! policy is told of a strike.

use motion_formats::body::Body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::layout::{Layout, Unit};

use crate::layout_terms::{term, xyz};
use crate::tracking::layout::{corrections, observations};

/// The name of the layout.
pub const LAYOUT_NAME: &str = "strike";
/// The version of the layout.
pub const LAYOUT_VERSION: u32 = 1;

/// The layout of P12 spec, §5.3 for `body`: 188 numbers for the human body.
#[must_use]
pub fn layout(body: &Body) -> Layout {
    let mut observations = observations(body);
    observations.extend([
        term(
            "strike_told",
            Unit::One,
            vec!["told".to_owned()],
            "1 from the notice of a strike until the observation before the step after the one it is due in, else 0.",
        ),
        term(
            "strike_seconds",
            Unit::Second,
            vec!["seconds".to_owned()],
            "The time until the strike is due; 0 while none is told.",
        ),
        term(
            "strike_target",
            Unit::Metre,
            xyz(),
            "The target minus the doll's pelvis position, now, in the doll's pelvis frame; 0 while no strike is told.",
        ),
    ]);
    Layout {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: LAYOUT_NAME.to_owned(),
        layout_version: LAYOUT_VERSION,
        observations,
        actions: vec![corrections(body)],
    }
}
