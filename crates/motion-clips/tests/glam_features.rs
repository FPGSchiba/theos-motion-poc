//! Cargo joins the features of a crate across the workspace. Rapier builds `glam` without `std`,
//! so its maths runs on `libm`; a feature of ours that changes this would change what Rapier
//! computes (decision 1 of the P03 plan). This test reads the workspace and checks it.

#![cfg(test)]

use cargo_metadata::MetadataCommand;

const FORBIDDEN: [&str; 3] = ["std", "libm", "fast-math"];

// AC: MP-03.3
#[test]
fn no_member_asks_glam_for_std_libm_fast_math_or_the_defaults() {
    let metadata = MetadataCommand::new()
        .manifest_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml"))
        .no_deps()
        .exec()
        .expect("cargo metadata runs");
    let mut seen = 0;
    for package in &metadata.packages {
        for dependency in package.dependencies.iter().filter(|d| d.name == "glam") {
            seen += 1;
            assert!(
                !dependency.uses_default_features,
                "{} uses the default features of glam",
                package.name
            );
            for feature in &dependency.features {
                assert!(
                    !FORBIDDEN.contains(&feature.as_str()),
                    "{} asks glam for `{feature}`",
                    package.name
                );
            }
        }
    }
    assert!(
        seen > 0,
        "no member depends on glam; the test checks nothing"
    );
}
