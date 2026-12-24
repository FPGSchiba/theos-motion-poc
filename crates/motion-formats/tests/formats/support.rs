//! What the tests of every format share: finding the files of `docs/contracts/` and reading the
//! paths of an error.

use std::path::PathBuf;

use motion_formats::FormatError;

/// The folder `docs/contracts/` of the workspace.
pub fn contracts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("contracts")
}

/// The text of the example file `name` in `docs/contracts/examples/`.
pub fn example(name: &str) -> String {
    let path = contracts_dir().join("examples").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The text of the page `name` in `docs/contracts/`.
pub fn page(name: &str) -> String {
    let path = contracts_dir().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// `text` with the first `from` replaced by `to`. Fails when `from` is not in the text, so a
/// changed example cannot turn a test into one that tests nothing.
pub fn change(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "the text does not contain {from:?}");
    text.replacen(from, to, 1)
}

/// The paths of what a result complains about: every problem of an `Invalid` error, or the path
/// of a parse error. Empty for `Ok`. Fails for any other error.
pub fn paths(result: Result<(), FormatError>) -> Vec<String> {
    match result {
        Ok(()) => Vec::new(),
        Err(FormatError::Invalid(problems)) => problems.into_iter().map(|p| p.path).collect(),
        Err(FormatError::Parse { path, .. }) => vec![path],
        Err(other) => panic!("unexpected error: {other}"),
    }
}
