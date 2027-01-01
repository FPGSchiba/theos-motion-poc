//! The words of the table are those of §4 of the umbrella spec, so that no limit drifts in code.

use motion_compare::{Entry, Limit, table};
use motion_formats::results::Question;

/// §4 of the umbrella.
fn section() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/specs/00-umbrella.md"
    );
    let text = std::fs::read_to_string(path).unwrap();
    between(&text, "\n## 4. ", "\n## 5. ").to_owned()
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let (_, rest) = text.split_once(start).unwrap();
    rest.split_once(end).unwrap().0
}

/// The text with every run of white space made one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The rows of the only table in `text`, without its header.
fn rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('|')?.strip_suffix('|'))
        .skip(2)
        .map(|line| line.split('|').map(one_line).collect())
        .collect()
}

/// The cells of the limit, as many as the table of its question has.
fn cells(limit: &Limit) -> Vec<&'static str> {
    match *limit {
        Limit::Grades { good, between, bad } => vec![good, between, bad],
        Limit::Pass(words) => vec![words],
        Limit::Recorded(words) => vec![words, "", ""],
    }
}

fn entries(question: Question) -> impl Iterator<Item = &'static Entry> {
    table()
        .iter()
        .filter(move |entry| entry.question == question)
}

// AC: MP-11.1
#[test]
fn every_measure_and_limit_is_in_the_umbrella() {
    let section = one_line(&section());
    for entry in table() {
        for text in cells(&entry.limit).into_iter().chain([entry.measure]) {
            assert!(section.contains(text), "`{text}` is not in §4");
        }
    }
}

// AC: MP-11.1
#[test]
fn every_row_of_the_umbrella_has_an_entry_with_its_cells() {
    let section = section();
    for (question, start, end, count) in [
        (Question::R1, "**R1 ", "**R2 ", 4),
        (Question::R3, "**R3 ", "**R4 ", 5),
    ] {
        let given: Vec<Vec<&str>> = entries(question)
            .map(|entry| {
                let mut row = vec![entry.measure];
                row.extend(cells(&entry.limit));
                row
            })
            .collect();
        let umbrella = rows(between(&section, start, end));
        assert_eq!(umbrella.len(), count);
        assert_eq!(umbrella, given);
    }
}

// AC: MP-11.1
#[test]
fn both_sentences_of_r2_have_an_entry() {
    let section = one_line(&section());
    let (_, sentences) = between(&section, "**R2 ", "**R3 ")
        .split_once("(P09) ")
        .unwrap();
    let r2: Vec<_> = entries(Question::R2).collect();
    assert_eq!(r2.len(), 2);
    let [episodes, throughput] = [r2[0], r2[1]];
    assert_eq!(
        sentences.trim(),
        format!(
            "{} {}. {} {}.",
            episodes.limit, episodes.measure, throughput.measure, throughput.limit
        )
    );
}

// AC: MP-12.2
#[test]
fn every_clause_of_r4_has_an_entry() {
    let section = one_line(&section());
    let (_, sentence) = section.split_once("**R4 ").unwrap();
    let (_, sentence) = sentence.split_once("(P12) ").unwrap();
    let r4: Vec<_> = entries(Question::R4).collect();
    assert_eq!(r4.len(), 3);
    let [target, time, spread] = [r4[0], r4[1], r4[2]];
    assert_eq!(
        sentence.trim(),
        format!(
            "{} {} (DeepMimic reached 99 % at 0.2 m with a task reward); {} in {}; {} {}.",
            target.limit, target.measure, time.measure, time.limit, spread.measure, spread.limit
        )
    );
}

// AC: MP-11.1
#[test]
fn the_grades_of_a_limit_are_written_with_their_names() {
    assert_eq!(
        table()[1].limit.to_string(),
        "good: 3–12 %; in between: 1–3 % or 12–20 %; bad: below 1 % or above 20 %"
    );
}
