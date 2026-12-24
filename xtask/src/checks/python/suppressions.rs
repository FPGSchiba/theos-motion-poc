//! The suppressions in a `#` comment, as ruff 0.17 and the type checkers recognise them.
//!
//! ruff's own reader of these comments is not published as a crate. This one knows how a directive
//! starts, not everything ruff checks inside it: ruff reports a malformed one itself.
//!
//! - `noqa` in any case: alone, before a space, or with `:` and a rule code. The same after
//!   `ruff:` or `flake8:`, for the whole file.
//! - `ruff: ignore[…]`, `ruff: disable[…]` and `ruff: file-ignore[…]`. `ruff: enable[…]` ends a
//!   `disable` and suppresses nothing.
//! - `type: ignore`, alone, before a space, or with `[…]`.
//!
//! A directive starts right after a `#`, which need not be the first of the comment.

/// The directives of ruff that take a list of rules in brackets, each with its name in findings.
const RUFF_LISTS: [(&str, &str); 3] = [
    ("ignore", "ruff: ignore"),
    ("disable", "ruff: disable"),
    ("file-ignore", "ruff: file-ignore"),
];

/// One suppression in a comment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Suppression {
    /// What it is, such as `ruff: noqa`.
    pub name: &'static str,
    /// Whether ` - ` and a text follow it, before the next suppression of the comment.
    pub has_reason: bool,
}

/// The suppressions in `comment`, the text of a comment from its first `#`.
pub(super) fn suppressions(comment: &str) -> Vec<Suppression> {
    let found: Vec<(usize, &'static str)> = comment
        .match_indices('#')
        .filter_map(|(at, _)| Some((at, directive(&comment[at + 1..])?)))
        .collect();
    let ends = found
        .iter()
        .skip(1)
        .map(|(at, _)| *at)
        .chain([comment.len()]);
    found
        .iter()
        .zip(ends)
        .map(|(&(start, name), end)| Suppression {
            name,
            has_reason: comment[start..end]
                .split_once(" - ")
                .is_some_and(|(_, reason)| !reason.trim().is_empty()),
        })
        .collect()
}

/// The directive that `text`, what follows a `#`, starts with.
fn directive(text: &str) -> Option<&'static str> {
    let text = text.trim_start();
    if is_noqa(text) {
        return Some("noqa");
    }
    if let Some(rest) = text.strip_prefix("type:") {
        let rest = rest.trim_start().strip_prefix("ignore")?;
        return (ends_word(rest) || rest.starts_with('[')).then_some("type: ignore");
    }
    if let Some(rest) = after_key(text, "flake8") {
        return is_noqa(rest).then_some("flake8: noqa");
    }
    let rest = after_key(text, "ruff")?;
    if is_noqa(rest) {
        return Some("ruff: noqa");
    }
    RUFF_LISTS
        .iter()
        .find(|(word, _)| {
            rest.strip_prefix(word)
                .and_then(|list| list.trim_start().strip_prefix('['))
                .is_some_and(|list| list.contains(']'))
        })
        .map(|(_, name)| *name)
}

/// What follows `key` and a colon at the start of `text`.
fn after_key<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(key)?.trim_start().strip_prefix(':')?;
    Some(rest.trim_start())
}

/// Whether `text` starts with a `noqa` that ruff acts on. With a colon it needs a rule code after
/// it: ruff rejects `noqa: why`.
fn is_noqa(text: &str) -> bool {
    let Some((word, rest)) = text.split_at_checked("noqa".len()) else {
        return false;
    };
    if !word.eq_ignore_ascii_case("noqa") {
        return false;
    }
    match rest.trim_start().strip_prefix(':') {
        Some(codes) => {
            starts_with_code(codes.trim_start_matches(|c: char| c == ',' || c.is_whitespace()))
        }
        None => ends_word(rest),
    }
}

/// Whether `text` starts with a rule code such as `F401`: capital letters, then digits. Another
/// code may follow without a separator: ruff warns about `F401F841` and acts on both.
fn starts_with_code(text: &str) -> bool {
    let digits = text.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let rest = digits.trim_start_matches(|c: char| c.is_ascii_digit());
    digits.len() < text.len()
        && rest.len() < digits.len()
        && (ends_word(rest) || rest.starts_with(',') || starts_with_code(rest))
}

/// Whether a word that `rest` follows is over: at the end, a space or the next `#`.
fn ends_word(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_none_or(|c| c.is_whitespace() || c == '#')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(comment: &str) -> Vec<&'static str> {
        suppressions(comment).iter().map(|s| s.name).collect()
    }

    // AC: MP-00.7
    #[test]
    fn each_kind_has_its_name() {
        for (comment, name) in [
            ("# noqa", "noqa"),
            ("# ruff: noqa", "ruff: noqa"),
            ("# flake8: noqa: F401", "flake8: noqa"),
            ("# ruff: ignore[F401]", "ruff: ignore"),
            ("# ruff: disable[F401]", "ruff: disable"),
            ("# ruff: file-ignore[F401]", "ruff: file-ignore"),
            ("# type: ignore", "type: ignore"),
        ] {
            assert_eq!(names(comment), [name], "{comment}");
        }
    }

    #[test]
    fn a_reason_belongs_to_the_directive_before_it() {
        let both = suppressions("# type: ignore[x]  # noqa: F401 - see #12");
        assert_eq!(
            both,
            [
                Suppression {
                    name: "type: ignore",
                    has_reason: false
                },
                Suppression {
                    name: "noqa",
                    has_reason: true
                },
            ]
        );
    }

    #[test]
    fn text_shorter_than_a_directive_or_not_ascii_is_none() {
        for comment in ["#", "# no", "# noü x", "# €€", "##", "# ruff:", "# type:"] {
            assert_eq!(names(comment), Vec::<&str>::new(), "{comment}");
        }
    }
}
