//! The viewer that is started has the version of the SDK that writes the recordings.

use std::path::Path;

use motion_viewer::launch::RERUN_VERSION;

// AC: MP-04.3
#[test]
fn the_viewer_has_the_version_of_the_sdk() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    let text = std::fs::read_to_string(path).expect("Cargo.lock is committed");
    let lock: toml::Table = text.parse().expect("Cargo.lock is TOML");
    let versions: Vec<&str> = lock["package"]
        .as_array()
        .expect("a list of packages")
        .iter()
        .filter(|package| package["name"].as_str() == Some("rerun"))
        .filter_map(|package| package["version"].as_str())
        .collect();
    assert_eq!(versions, [RERUN_VERSION]);
}
