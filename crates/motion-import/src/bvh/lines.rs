//! Line numbers, counted as the BVH parser counts them: from 1, a line ends at LF, CRLF or a bare
//! CR, a leading BOM is no line, and a final line end starts no further line.

use baozi_import::util::text::TextScanner;

/// The line of the byte at `offset`; an offset at or past the end is the last line that is not
/// blank (line 1 when every line is).
pub(super) fn of_offset(bytes: &[u8], offset: usize) -> usize {
    if offset >= bytes.len() {
        return last_not_blank(bytes);
    }
    (1 + breaks(&bytes[..offset])).min(count(bytes))
}

fn last_not_blank(bytes: &[u8]) -> usize {
    let (mut line, mut last) = (1, 1);
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' || (b == b'\r' && bytes.get(i + 1) != Some(&b'\n')) {
            line += 1;
        } else if !b.is_ascii_whitespace() {
            last = line;
        }
    }
    last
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

/// Where the header words of a BVH text are, found by one walk over its tokens.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Landmarks {
    /// The line of the second `ROOT` declaration.
    pub second_root: Option<usize>,
    /// The line of the `Frames` token after `MOTION`.
    pub frames: Option<usize>,
    /// The line of the `Time:` word of `Frame Time:` (the words may stand on different lines).
    pub frame_time: Option<usize>,
}

/// Walks the tokens as the parser reads them: whitespace and the braces split them, lines come
/// from the scanner of the parser. A `ROOT` or `JOINT` keyword starts a name (which may hold
/// spaces and the word `ROOT`) that ends at the next brace. `MOTION` at depth 0 ends the hierarchy.
pub(super) fn landmarks(text: &str) -> Landmarks {
    let mut found = Landmarks::default();
    let (mut depth, mut roots, mut in_name, mut in_motion) = (0_usize, 0, false, false);
    let mut seen_frame = false;
    for line in TextScanner::new(text) {
        for token in tokens(line.text) {
            if in_motion {
                if token.starts_with("Frames") {
                    found.frames = Some(line.number);
                } else if found.frames.is_some() && token == "Frame" {
                    seen_frame = true;
                } else if seen_frame && token.starts_with("Time") {
                    found.frame_time = Some(line.number);
                    return found;
                }
                continue;
            }
            match token {
                "{" => {
                    depth += 1;
                    in_name = false;
                }
                "}" => {
                    depth = depth.saturating_sub(1);
                    in_name = false;
                }
                _ if in_name => {}
                "ROOT" => {
                    roots += 1;
                    in_name = true;
                    if roots == 2 {
                        found.second_root = Some(line.number);
                    }
                }
                "JOINT" => in_name = true,
                "MOTION" if depth == 0 => in_motion = true,
                _ => {}
            }
        }
    }
    found
}

/// The tokens of one line: separated by whitespace, with `{` and `}` as tokens of their own.
fn tokens(line: &str) -> impl Iterator<Item = &str> {
    let mut rest = line;
    std::iter::from_fn(move || {
        rest = rest.trim_ascii_start();
        let first = rest.chars().next()?;
        let len = if first == '{' || first == '}' {
            1
        } else {
            rest.find(|c: char| c.is_ascii_whitespace() || c == '{' || c == '}')
                .unwrap_or(rest.len())
        };
        let (token, tail) = rest.split_at(len);
        rest = tail;
        Some(token)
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
        assert_eq!(of_offset(b"a\nb\n\n \n", 99), 2);
    }

    #[test]
    fn the_last_rows_skip_blank_lines() {
        assert_eq!(last_rows("h\n1\n\n2\n \n3\n", 2), [4, 6]);
        assert_eq!(last_rows("", 2), Vec::<usize>::new());
    }

    #[test]
    fn a_joint_named_root_is_no_root_line() {
        let found = landmarks("ROOT a\n JOINT ROOT\n{ }\nROOT b\n{ }\nMOTION\nFrames: 2");
        assert_eq!(found.second_root, Some(4));
        assert_eq!(found.frames, Some(7));
    }

    #[test]
    fn the_frame_time_is_found_also_when_its_words_are_split() {
        let found = landmarks("MOTION\nFrames: 2\nFrame Time: 1");
        assert_eq!((found.frames, found.frame_time), (Some(2), Some(3)));
        let found = landmarks("MOTION\nFrames:\n2\nFrame\nTime:\n1");
        assert_eq!((found.frames, found.frame_time), (Some(2), Some(5)));
    }

    #[test]
    fn nothing_found_is_none() {
        assert_eq!(landmarks("ROOT a { }\nMOTION\n"), Landmarks::default());
    }
}
