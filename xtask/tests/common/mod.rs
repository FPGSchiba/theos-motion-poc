//! Reads the documents and files of this repository for the tests that hold them to rules.

use std::error::Error;
use std::fs;
use std::path::Path;

use xtask::code_paths::CodePaths;

/// The text of the file `path` of this repository, given from the root with `/`.
///
/// Fails for a non-code path: a pull request that changes only such paths does not run the tests,
/// so a test that reads one could turn `main` red. The file belongs in `gate_docs` and
/// `always_code` of `gate/code-paths.toml`.
pub fn read(path: &str) -> Result<String, Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask has no parent folder")?;
    if CodePaths::load(root)?.is_non_code(path) {
        return Err(format!("{path} is read by a test, but a change to it runs no test").into());
    }
    fs::read_to_string(root.join(path)).map_err(|error| format!("{path}: {error}").into())
}
