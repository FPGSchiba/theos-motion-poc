//! Writing Markdown: escaped texts and tables. Texts come from file names and command lines, so a
//! bar or a backslash in them must not change the page.

/// The characters that mean something inside a line or a cell. `~` strikes through and `$` starts
/// a formula on GitHub. `>` and `]` mean nothing once `<` and `[` are escaped.
const SPECIAL: [char; 10] = ['\\', '|', '`', '*', '_', '<', '[', '&', '~', '$'];

/// `text` so that a reader of the rendered page sees it as it was typed. A line break becomes a
/// space, since it would end a row.
pub(super) fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.replace("\r\n", "\n").chars() {
        match c {
            '\n' | '\r' => escaped.push(' '),
            _ => {
                if SPECIAL.contains(&c) {
                    escaped.push('\\');
                }
                escaped.push(c);
            }
        }
    }
    escaped
}

/// A table without a line break at its end. Every cell is escaped here.
pub(super) fn table<const COLUMNS: usize>(
    header: [&str; COLUMNS],
    rows: impl IntoIterator<Item = [String; COLUMNS]>,
) -> String {
    let mut lines = vec![row(&header), row(&["---"; COLUMNS])];
    lines.extend(rows.into_iter().map(|cells| row(&cells)));
    lines.join("\n")
}

fn row(cells: &[impl AsRef<str>]) -> String {
    let cells: Vec<_> = cells.iter().map(|cell| escaped(cell.as_ref())).collect();
    format!("| {} |", cells.join(" | "))
}

#[cfg(test)]
mod tests {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

    use super::table;

    /// The text of every cell below the header. Anything but text in a cell is an error.
    fn cells(page: &str) -> Vec<String> {
        let mut cells = Vec::new();
        let mut inside = false;
        let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_MATH;
        for event in Parser::new_ext(page, options) {
            match event {
                Event::Start(Tag::TableCell) => {
                    inside = true;
                    cells.push(String::new());
                }
                Event::End(TagEnd::TableCell) => inside = false,
                Event::Text(text) if inside => cells.last_mut().unwrap().push_str(&text),
                other => assert!(!inside, "{other:?}"),
            }
        }
        cells.split_off(2)
    }

    // AC: MP-11.2
    #[test]
    fn an_escaped_text_is_read_as_it_was_typed() {
        for text in [
            "a | b",
            "`code` and one `",
            r"C:\my runs\_new\[1]\.r1.json",
            r"D:\ends with\",
            r"a \| b \\| c",
            "*x*",
            "<b>",
            "_a_",
            "[x](y)",
            "&amp;",
            "~~x~~",
            "$x$",
            "--run a --out b",
        ] {
            let page = table(["A", "B"], [[text.to_owned(), "end".to_owned()]]);
            assert_eq!(cells(&page), [text, "end"]);
        }
    }

    // AC: MP-11.2
    #[test]
    fn a_line_break_becomes_a_space() {
        let page = table(["A", "B"], [["a\r\nb\nc\rd".to_owned(), "end".to_owned()]]);
        assert_eq!(page.lines().count(), 3);
        assert_eq!(cells(&page), ["a b c d", "end"]);
    }
}
