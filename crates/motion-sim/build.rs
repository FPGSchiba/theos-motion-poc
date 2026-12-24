//! Gives the crate the profile it is built with, so that a bench can say `release` or `debug`.

use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let profile = std::env::var("PROFILE")?;
    let mut out = std::io::stdout();
    writeln!(out, "cargo::rustc-env=MOTION_BUILD_PROFILE={profile}")?;
    writeln!(out, "cargo::rerun-if-changed=build.rs")?;
    Ok(())
}
