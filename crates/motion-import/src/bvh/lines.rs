//! Line numbers, counted as the BVH parser counts them: from 1, a line ends at LF, CRLF or a bare
//! CR, a leading BOM is no line, and a final line end starts no further line.

use baozi_import::util::text::TextScanner;

/// The line of the byte at `offset`; an offset at or past the end is the last line.
pub(super) fn of_offset(bytes: &[u8], offset: usize) -> usize {
    let before = breaks(&bytes[..offset.min(bytes.len())]);
    (1 + before).min(count(bytes))
}

/// How many lines the bytes have; an empty file has one.
fn count(bytes: &[u8]) -> usize {
    let ends_with_break = matches!(bytes.last(), Some(b'\n' | b'\r'));
    (1 + breaks(bytes) - usize::from(ends_with_break)).max(1)
}

/// How many line ends the bytes hold; a CRLF is one.
fn breaks(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .enumerate()
        .filter(|&(i, &b)| b == b'\n' || (b == b'\r' && bytes.get(i + 1) != Some(&b'\n')))
        .count()
}

/// The numbers of the last `count` lines that are not blank: the frame rows of a file the parser
/// accepted. Empty when the file has fewer.
pub(super) fn last_rows(text: &str, count: usize) -> Vec<usize> {
    let mut rows: Vec<usize> = TextScanner::new(text)
        .filter(|line| !line.text.trim_ascii().is_empty())
        .map(|line| line.number)
        .collect();
    let first = rows.len().saturating_sub(count);
    rows.split_off(first)
}

/// The line of the second `ROOT` declaration, which starts with that word.
pub(super) fn second_root(text: &str) -> usize {
    TextScanner::new(text)
        .filter(|line| starts_with_word(line.text, "ROOT"))
        .nth(1)
        .map_or(1, |line| line.number)
}

/// The line of the `Frames:` header: the last line before `before` (a line number; `usize::MAX`
/// for the whole text) that starts with `Frames`.
pub(super) fn frames_header(text: &str, before: usize) -> usize {
    TextScanner::new(text)
        .take_while(|line| line.number < before)
        .filter(|line| starts_with_word(line.text, "Frames"))
        .last()
        .map_or(1, |line| line.number)
}

fn starts_with_word(line: &str, word: &str) -> bool {
    line.trim_ascii_start()
        .strip_prefix(word)
        .is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|c| c.is_whitespace() || c == ':' || c == '{')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_count_lf_crlf_and_bare_cr_alike() {
        for text in ["a\nb\nc", "a\r\nb\r\nc", "a\rb\rc"] {
            let bytes = text.as_bytes();
            let at_c = bytes.len() - 1;
            assert_eq!(of_offset(bytes, 0), 1, "{text:?}");
            assert_eq!(of_offset(bytes, at_c), 3, "{text:?}");
        }
    }

    #[test]
    fn past_the_end_is_the_last_line_and_a_final_break_adds_none() {
        assert_eq!(of_offset(b"a\nb\n", 99), 2);
        assert_eq!(of_offset(b"a\r\nb\r\n", 6), 2);
        assert_eq!(of_offset(b"", 0), 1);
        assert_eq!(of_offset(b"\n", 5), 1);
    }

    #[test]
    fn the_last_rows_skip_blank_lines() {
        assert_eq!(last_rows("h\n1\n\n2\n \n3\n", 2), [4, 6]);
        assert_eq!(last_rows("", 2), Vec::<usize>::new());
    }

    #[test]
    fn a_joint_named_root_is_no_root_line() {
        assert_eq!(second_root("ROOT a\n JOINT ROOT\nROOT b\n"), 3);
    }
}
