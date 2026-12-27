//! Writes the three synthetic clips of the tests to a folder:
//!
//! ```text
//! cargo run -p motion-drive --example synthetic_clips -- <FOLDER>
//! ```
//!
//! `<FOLDER>/clips/walk.clip.json` is the synthetic walk and `<FOLDER>/clips/cross_right.clip.json`
//! the synthetic punch, the names that the scenes use; `<FOLDER>/clips/guard_punch.clip.json` is the
//! synthetic punch from a guard. All are formulas, not motion data. The tests of Python and of the CLI
//! read these files, because `sin` of the standard library may differ between systems and a run's config
//! holds the hash of its clip.

use std::error::Error;
use std::fs;
use std::path::PathBuf;

use motion_formats::clip;

#[expect(
    clippy::expect_used,
    dead_code,
    reason = "the file is shared with the tests, which may expect and which use more of it than this program"
)]
#[path = "../tests/drive/synthetic.rs"]
mod synthetic;

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args_os().nth(1).ok_or("which folder?")?).join("clips");
    fs::create_dir_all(&folder)?;
    let body = synthetic::human();
    for (file, clip) in [
        ("walk.clip.json", synthetic::walk(&body)),
        ("cross_right.clip.json", synthetic::punch(&body)),
        ("guard_punch.clip.json", synthetic::guard_punch(&body)),
    ] {
        fs::write(folder.join(file), clip::save(&clip)?)?;
    }
    Ok(())
}
