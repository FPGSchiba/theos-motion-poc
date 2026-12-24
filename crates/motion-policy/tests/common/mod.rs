//! Helpers of the tests: the stored pendulum checkpoint, copied so a test can break it.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use motion_formats::layout::{self, Layout};
use motion_formats::physics::{JointKind, PhysicsSettings};

/// Result type of every test.
pub type TestResult = Result<(), Box<dyn Error>>;

/// A copy of the stored checkpoint in a temporary folder.
pub struct Checkpoint {
    pub dir: tempfile::TempDir,
}

impl Checkpoint {
    /// Copies `tests/fixtures/pendulum/checkpoint`.
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let source = fixture().join("checkpoint");
        for entry in fs::read_dir(source)? {
            let path = entry?.path();
            if let Some(name) = path.file_name().filter(|n| *n != "state.pt") {
                fs::copy(&path, dir.path().join(name))?;
            }
        }
        Ok(Self { dir })
    }

    /// The folder to load.
    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// The layout that is stored in the copy.
    pub fn layout(&self) -> Result<Layout, Box<dyn Error>> {
        Ok(layout::load(&fs::read_to_string(
            self.path().join("layout.json"),
        )?)?)
    }

    /// Overwrites a file of the copy.
    pub fn write(&self, name: &str, content: impl AsRef<[u8]>) -> Result<(), Box<dyn Error>> {
        fs::write(self.path().join(name), content)?;
        Ok(())
    }
}

/// The folder `tests/fixtures/pendulum`.
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pendulum")
}

/// Physics settings as G1 asks for them.
pub fn physics() -> PhysicsSettings {
    PhysicsSettings {
        rapier_version: "0.36.1".to_owned(),
        features: vec!["dim3".to_owned(), "f32".to_owned(), "std".to_owned()],
        steps_per_second: 60,
        gravity: [0.0, -9.81, 0.0],
        joints: JointKind::Impulse,
        solver_iterations: 8,
        internal_pgs_iterations: 1,
        stabilization_iterations: 1,
        warmstart_joints: true,
        max_ccd_substeps: 1,
    }
}
