//! The rules that pick a checkpoint of a run folder: the newest or a named one for every task, and
//! for a run with a curriculum the newest whose level was passed (spec §5.8, item 1).

use std::path::{Path, PathBuf};

use anyhow::{Context, bail, ensure};
use serde::Deserialize;

/// The file of a checkpoint folder that says how its segment went.
const CURRICULUM: &str = "curriculum.json";

/// How the segment that ended with a checkpoint went: the `curriculum.json` of the trainer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    /// The level the segment played, from 1.
    pub level: usize,
    /// The share of the episodes that ended in the segment and were cut off by their time limit;
    /// none when no episode ended. The key must be there, as in the trainer's reading.
    #[serde(deserialize_with = "Option::deserialize")]
    pub success: Option<f64>,
    /// The episodes that ended in the segment.
    pub episodes: u64,
    /// Whether the level was passed.
    pub passed: bool,
}

/// By which rule a checkpoint was chosen; the results file says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The newest checkpoint whose level was passed.
    NewestPassed,
    /// No level was passed: the newest checkpoint.
    NewestNonePassed,
    /// `--checkpoint` named it.
    Named,
}

impl Rule {
    /// The rule as the condition `checkpoint_rule` of a value says it.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::NewestPassed => "newest passed",
            Self::NewestNonePassed => "newest, none passed",
            Self::Named => "named",
        }
    }
}

/// The checkpoint of iteration `named`, or the newest; `found` are those in `folder`, sorted, the
/// oldest first.
///
/// # Errors
/// No checkpoint, or none of that iteration.
pub fn newest_or_named(
    folder: &Path,
    found: &[(u64, PathBuf)],
    named: Option<u64>,
) -> anyhow::Result<(u64, PathBuf)> {
    let chosen = match named {
        None => found.last(),
        Some(iteration) => found.iter().find(|(i, _)| *i == iteration),
    };
    if let Some(chosen) = chosen {
        return Ok(chosen.clone());
    }
    let Some(iteration) = named else {
        bail!("{} holds no checkpoint", folder.display());
    };
    let there: Vec<String> = found.iter().map(|(i, _)| i.to_string()).collect();
    bail!(
        "there is no checkpoint of iteration {iteration} in {}; there are: {}",
        folder.display(),
        if there.is_empty() {
            "none".to_owned()
        } else {
            there.join(", ")
        }
    )
}

/// The newest checkpoint whose level was passed, or the one named; the newest when none was
/// passed. It also gives the segment of the chosen checkpoint and the rule.
///
/// # Errors
/// No checkpoint, or none of the named iteration, or a `curriculum.json` that is missing or not
/// valid; the error names its path.
pub fn newest_passed_or_named(
    folder: &Path,
    found: &[(u64, PathBuf)],
    named: Option<u64>,
) -> anyhow::Result<(u64, PathBuf, Segment, Rule)> {
    if named.is_some() {
        let (iteration, path) = newest_or_named(folder, found, named)?;
        let segment = read_segment(&path)?;
        return Ok((iteration, path, segment, Rule::Named));
    }
    let (newest, newest_path) = newest_or_named(folder, found, None)?;
    let newest_segment = read_segment(&newest_path)?;
    if newest_segment.passed {
        return Ok((newest, newest_path, newest_segment, Rule::NewestPassed));
    }
    // The newest is read once; the older ones only until one was passed.
    for (iteration, path) in found.iter().rev().skip(1) {
        let segment = read_segment(path)?;
        if segment.passed {
            return Ok((*iteration, path.clone(), segment, Rule::NewestPassed));
        }
    }
    Ok((newest, newest_path, newest_segment, Rule::NewestNonePassed))
}

/// The `curriculum.json` in the checkpoint folder `checkpoint`.
fn read_segment(checkpoint: &Path) -> anyhow::Result<Segment> {
    let path = checkpoint.join(CURRICULUM);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    let segment: Segment =
        serde_json::from_str(&text).with_context(|| format!("{} is not valid", path.display()))?;
    ensure!(
        segment.level >= 1,
        "{}: the level is {}, but levels start at 1",
        path.display(),
        segment.level
    );
    ensure!(
        segment.success.is_none_or(|s| (0.0..=1.0).contains(&s)),
        "{}: the success is {:?}, but it is a share from 0 to 1",
        path.display(),
        segment.success
    );
    Ok(segment)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    type Found = Vec<(u64, PathBuf)>;

    /// Checkpoint folders 2, 4 and 6 in a temporary folder; `segments` are the texts of their
    /// `curriculum.json` (none: no file).
    fn folder(
        segments: [Option<&str>; 3],
    ) -> Result<(tempfile::TempDir, Found), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let mut found = Vec::new();
        for (iteration, segment) in [2_u64, 4, 6].into_iter().zip(segments) {
            let path = root.path().join(format!("{iteration:06}"));
            fs::create_dir(&path)?;
            if let Some(text) = segment {
                fs::write(path.join("curriculum.json"), text)?;
            }
            found.push((iteration, path));
        }
        Ok((root, found))
    }

    fn segment(level: usize, passed: bool) -> String {
        format!("{{\"level\": {level}, \"success\": 0.5, \"episodes\": 9, \"passed\": {passed}}}")
    }

    /// The folder of the levels 1, 2 and 3, each passed or not.
    fn levels(passed: [bool; 3]) -> Result<(tempfile::TempDir, Found), Box<dyn std::error::Error>> {
        let texts = [
            segment(1, passed[0]),
            segment(2, passed[1]),
            segment(3, passed[2]),
        ];
        folder([Some(&texts[0]), Some(&texts[1]), Some(&texts[2])])
    }

    // AC: MP-10.3
    #[test]
    fn the_newest_checkpoint_whose_level_was_passed() -> TestResult {
        let (root, found) = levels([true, true, false])?;
        let chosen = newest_passed_or_named(root.path(), &found, None)?;
        assert_eq!((chosen.0, chosen.3), (4, Rule::NewestPassed));
        assert!(chosen.1.ends_with("000004"));
        assert_eq!(chosen.2.level, 2);
        assert!(chosen.2.passed);
        Ok(())
    }

    // AC: MP-10.3
    #[test]
    fn when_no_level_was_passed_it_is_the_newest() -> TestResult {
        let (root, found) = levels([false, false, false])?;
        let chosen = newest_passed_or_named(root.path(), &found, None)?;
        assert_eq!((chosen.0, chosen.3), (6, Rule::NewestNonePassed));
        assert_eq!(chosen.2.level, 3);
        Ok(())
    }

    // AC: MP-10.3
    #[test]
    fn a_named_checkpoint_is_named_whether_or_not_it_was_passed() -> TestResult {
        let (root, found) = levels([true, true, false])?;
        for (named, level) in [(6, 3), (2, 1)] {
            let chosen = newest_passed_or_named(root.path(), &found, Some(named))?;
            assert_eq!((chosen.0, chosen.3), (named, Rule::Named));
            assert_eq!(chosen.2.level, level);
        }
        let error =
            newest_passed_or_named(root.path(), &found, Some(5)).expect_err("no checkpoint 5");
        let text = format!("{error:#}");
        assert!(
            text.contains("iteration 5") && text.contains("2, 4, 6"),
            "{text}"
        );
        Ok(())
    }

    // AC: MP-10.3
    #[test]
    fn a_missing_or_malformed_curriculum_names_its_path() -> TestResult {
        let good = segment(1, true);
        let cases: [(Option<&str>, &str); 7] = [
            (None, "cannot read"),
            (Some("not json"), "is not valid"),
            (
                Some(r#"{"level": 1, "success": 0.5, "episodes": 1}"#),
                "is not valid",
            ),
            (
                Some(r#"{"level": 1, "episodes": 1, "passed": true}"#),
                "is not valid",
            ),
            (
                Some(r#"{"level": 1, "success": 0.5, "episodes": 1, "passed": true, "x": 1}"#),
                "is not valid",
            ),
            (
                Some(r#"{"level": 0, "success": 0.5, "episodes": 1, "passed": true}"#),
                "level",
            ),
            (
                Some(r#"{"level": 1, "success": 1.5, "episodes": 1, "passed": true}"#),
                "success",
            ),
        ];
        for (bad, word) in cases {
            // The newest is looked at first, so the bad one is the newest.
            let (root, found) = folder([Some(&good), Some(&good), bad])?;
            let path = found[2].1.join("curriculum.json").display().to_string();
            for named in [None, Some(6)] {
                let error =
                    newest_passed_or_named(root.path(), &found, named).expect_err("a bad file");
                let text = format!("{error:#}");
                assert!(text.contains(&path), "{text}");
                assert!(text.contains(word), "{word}: {text}");
            }
        }
        Ok(())
    }

    // AC: MP-10.3
    #[test]
    fn a_success_of_null_is_a_segment_without_episodes() -> TestResult {
        let text = r#"{"level": 1, "success": null, "episodes": 0, "passed": false}"#;
        let (root, found) = folder([Some(text), Some(text), Some(text)])?;
        let chosen = newest_passed_or_named(root.path(), &found, None)?;
        assert_eq!(chosen.2.success, None);
        Ok(())
    }

    // AC: MP-10.3
    #[test]
    fn the_newest_or_the_named_checkpoint_needs_no_curriculum() -> TestResult {
        let (root, found) = folder([None, None, None])?;
        assert_eq!(newest_or_named(root.path(), &found, None)?.0, 6);
        assert_eq!(newest_or_named(root.path(), &found, Some(2))?.0, 2);
        let text = format!(
            "{:#}",
            newest_or_named(root.path(), &found, Some(3)).expect_err("no 3")
        );
        assert!(
            text.contains("iteration 3") && text.contains("2, 4, 6"),
            "{text}"
        );
        let none = format!(
            "{:#}",
            newest_or_named(root.path(), &[], None).expect_err("none")
        );
        assert!(none.contains("no checkpoint"), "{none}");
        Ok(())
    }
}
