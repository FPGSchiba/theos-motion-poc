//! The clip of the synthetic walk is the same, byte for byte, on every machine (§5.6).

use std::fmt::Write;

use motion_formats::clip;
use sha2::{Digest, Sha256};

use crate::synth::{WALK_CUT, run, walk_text};
use motion_import::shape::Play;

/// The SHA-256 of the saved clip. It was computed by running this test once and copying what it
/// printed, on macOS (Apple silicon); CI runs it on Linux, Windows and macOS. A difference between
/// systems is exactly the fault this test looks for: some maths of the import, the cut, the
/// retargeting or the closing used a function that is not the same on every machine.
const SHA256: &str = "451ea700e7261fc395e436148efd371ed644964e6525d8f4af3b4c558feb486f";

// AC: MP-03.5
#[test]
fn the_synthetic_walk_hashes_the_same_on_every_machine() {
    let clip = run(&walk_text(), WALK_CUT, &Play::Cycle);
    let text = clip::save(&clip).expect("saves");
    let hash: String =
        Sha256::digest(text.as_bytes())
            .iter()
            .fold(String::new(), |mut hex, byte| {
                write!(hex, "{byte:02x}").expect("writing to a string");
                hex
            });
    assert_eq!(hash, SHA256, "the saved clip is {} bytes", text.len());
}
