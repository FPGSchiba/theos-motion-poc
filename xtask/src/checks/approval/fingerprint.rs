//! The fingerprint of a pull request: what an approval is tied to (`docs/gate.md` §5).
//!
//! It is a SHA-256 over the protected content the pull request changes, and nothing else:
//!
//! - for each protected path, its entry of the raw diff from the merge base to the head: the mode
//!   and the full object id on both sides, so it moves with every byte, every mode and every
//!   binary;
//! - for each protected table that changed, the parsed table on both sides, so the rest of its
//!   file does not matter. A file that is not TOML counts with its whole text.
//!
//! So a push that changes only code keeps an approval, and so does a rebase onto a newer `main`
//! or a merge from `main` that leaves the same protected files and tables alone. `git patch-id`
//! is not used because it ignores whitespace by default.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};

use crate::Result;
use crate::git::Git;

use super::protected::{self, ProtectedPaths};

/// A fingerprint: 64 lower-case hex digits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fingerprint(pub String);

impl Fingerprint {
    /// The fingerprint written as `hex`, or `None` when it is not 64 lower-case hex digits.
    #[must_use]
    pub fn parse(hex: &str) -> Option<Self> {
        let valid = hex.len() == 64
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        valid.then(|| Self(hex.to_owned()))
    }
}

/// The fingerprint of what the changes from `merge_base` to `head` do to the content that `rules`
/// protect.
///
/// # Errors
///
/// Fails when either revision is unknown.
pub fn compute(
    git: &Git,
    rules: &ProtectedPaths,
    merge_base: &str,
    head: &str,
) -> Result<Fingerprint> {
    let mut hasher = Sha256::new();
    // Every part goes in behind its length, so that no two lists of parts read the same.
    let mut add = |part: &str| {
        hasher.update(part.len().to_string());
        hasher.update(":");
        hasher.update(part);
    };
    for change in git.diff_raw(merge_base, head)? {
        if rules.matches(&change.path) {
            add(&change.entry);
            add(&change.path);
        }
    }
    for change in protected::changed_tables(git, rules, merge_base, head)? {
        add(&change.rule.file);
        add(&change.rule.table);
        for side in [&change.before, &change.after] {
            let (kind, content) = side.content();
            add(kind);
            add(&content);
        }
    }
    let hex = hasher
        .finalize()
        .iter()
        .fold(String::new(), |mut hex, byte| {
            // Writing to a `String` cannot fail.
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    Ok(Fingerprint(hex))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_is_64_lower_case_hex_digits() {
        let hex = "0123456789abcdef".repeat(4);
        assert_eq!(Fingerprint::parse(&hex), Some(Fingerprint(hex)));
        assert_eq!(Fingerprint::parse(""), None);
        assert_eq!(Fingerprint::parse(&"a".repeat(63)), None);
        assert_eq!(Fingerprint::parse(&"a".repeat(65)), None);
        assert_eq!(Fingerprint::parse(&"A".repeat(64)), None);
        assert_eq!(Fingerprint::parse(&"g".repeat(64)), None);
        assert_eq!(Fingerprint::parse(&format!("{} ", "a".repeat(63))), None);
    }
}
