//! The layout `strike` v1: what it adds to that of `imitation`, and the exported file.

use std::path::Path;

use motion_formats::layout::Unit;
use motion_tasks::imitation;
use motion_tasks::strike::layout::{LAYOUT_NAME, LAYOUT_VERSION, layout};

use crate::synthetic::human;

// AC: MP-12.1
#[test]
fn the_layout_is_that_of_imitation_and_then_the_strike() {
    let body = human();
    let layout = layout(&body);
    let shared = imitation::layout::layout(&body);
    assert_eq!((layout.name.as_str(), layout.layout_version), ("strike", 1));
    assert_eq!((LAYOUT_NAME, LAYOUT_VERSION), ("strike", 1));
    let (first, own) = layout.observations.split_at(shared.observations.len());
    assert_eq!(first, shared.observations);
    assert_eq!(layout.actions, shared.actions);
    let own: Vec<(&str, u32, Unit)> = own
        .iter()
        .map(|term| (term.name.as_str(), term.size, term.unit))
        .collect();
    assert_eq!(
        own,
        [
            ("strike_told", 1, Unit::One),
            ("strike_seconds", 1, Unit::Second),
            ("strike_target", 3, Unit::Metre),
        ]
    );
    assert_eq!(
        (shared.observation_size(), layout.observation_size()),
        (183, 188)
    );
    motion_formats::layout::validate(&layout).expect("a valid layout");
}

// AC: MP-12.1
#[test]
fn the_exported_file_matches_the_layout() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../layouts");
    motion_formats::layout::check_exported(&layout(&human()), &folder)
        .expect("layouts/strike.v1.json is the layout");
}
