//! Finds the line of a key in the text of a RON file (a clip list or a joint map), for the
//! messages. The parser knows lines only for errors of its own; the rules are checked on the values.

/// The lines of a file with their comments cut off.
pub(crate) struct Lines {
    code: Vec<String>,
}

impl Lines {
    pub(crate) fn new(text: &str) -> Self {
        Self {
            code: text.lines().map(without_comment).collect(),
        }
    }

    /// The line (from 1) of the first place where `key` is set, in the whole text.
    pub(crate) fn key(&self, key: &str) -> Option<usize> {
        self.code
            .iter()
            .position(|line| values(line, key).next().is_some())
            .map(|index| index + 1)
    }

    /// The line (from 1) of the `nth` (from 0) place where `key` is set to the quoted string
    /// `value`. Two such places on one line are both on that line.
    pub(crate) fn keyed(&self, key: &str, value: &str, nth: usize) -> Option<usize> {
        let quoted = format!("\"{value}\"");
        let mut seen = 0;
        for (index, line) in self.code.iter().enumerate() {
            seen += values(line, key)
                .filter(|found| found.starts_with(&quoted))
                .count();
            if seen > nth {
                return Some(index + 1);
            }
        }
        None
    }

    /// The line (from 1) where the `nth` (from 0) clip called `name` starts.
    pub(crate) fn clip(&self, name: &str, nth: usize) -> Option<usize> {
        self.keyed("name", name, nth)
    }

    /// The line of `key` in the clip that starts at `start`, or `start` when it is not set there.
    pub(crate) fn clip_key(&self, start: usize, key: &str) -> usize {
        for (offset, line) in self.code.iter().enumerate().skip(start - 1) {
            if offset + 1 > start && values(line, "name").next().is_some() {
                break;
            }
            if values(line, key).next().is_some() {
                return offset + 1;
            }
        }
        start
    }
}

/// The text after every `key:` in `line` that is the whole word `key`.
fn values<'a>(line: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> {
    let mut from = 0;
    std::iter::from_fn(move || {
        while let Some(found) = line.get(from..)?.find(key) {
            let start = from + found;
            let end = start + key.len();
            from = end;
            let before = line[..start].chars().next_back();
            let after = line[end..].trim_start();
            if before.is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
                && let Some(value) = after.strip_prefix(':')
            {
                return Some(value.trim_start());
            }
        }
        None
    })
}

/// `line` up to a `//` that is not inside a string.
fn without_comment(line: &str) -> String {
    let (mut in_string, mut escaped) = (false, false);
    let mut chars = line.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
        } else if c == '"' {
            in_string = true;
        } else if c == '/' && chars.peek().is_some_and(|(_, next)| *next == '/') {
            return line[..index].to_owned();
        }
    }
    line.to_owned()
}
