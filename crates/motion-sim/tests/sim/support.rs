//! What the tests share: the body files of the workspace.

use std::path::PathBuf;

use motion_formats::body::{self, Body};

/// The human body, `bodies/human.body.ron`, loaded and validated.
pub fn human() -> Body {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("bodies")
        .join("human.body.ron");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    body::load(&text).unwrap_or_else(|e| panic!("{} does not load: {e}", path.display()))
}
