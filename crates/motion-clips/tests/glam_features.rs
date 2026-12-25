//! Cargo joins the features of a crate across the workspace, so a maths feature of ours (`libm`,
//! `fast-math`) would change what Rapier computes (decision 1 of the P03 plan). `std` is on through
//! Rapier itself (`glamx/std` of parry3d and `nalgebra/std`), so asking for it changes nothing, and
//! `glam`'s own functions with sines use the system's: ours call `libm` directly. This test reads
//! the workspace and checks that none of our crates asks for these features or for the defaults.

#![cfg(test)]

use cargo_metadata::MetadataCommand;

const FORBIDDEN: [&str; 2] = ["libm", "fast-math"];

// AC: MP-03.3
#[test]
fn no_member_asks_glam_for_libm_fast_math_or_the_defaults() {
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
