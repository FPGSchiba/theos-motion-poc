//! The rules of a layout that a parser cannot see.

use std::collections::HashSet;

use super::{Action, Layout, Observation};
use crate::checks::Checks;
use crate::error::FormatError;

/// Checks every rule of §6.3 and reports every broken one.
///
/// # Errors
/// [`FormatError::Invalid`] with one problem per broken rule.
pub fn validate(layout: &Layout) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    checks.require(
        is_file_name(&layout.name),
        "name",
        "must be non-empty and use only a-z, 0-9, - and _",
    );
    checks.require(
        layout.layout_version > 0,
        "layout_version",
        "must be 1 or more",
    );
    checks.require(
        !layout.observations.is_empty(),
        "observations",
        "must not be empty",
    );
    checks.require(!layout.actions.is_empty(), "actions", "must not be empty");
    checks.names(
        "observations",
        "name",
        layout.observations.iter().map(|term| term.name.as_str()),
    );
    checks.names(
        "actions",
        "name",
        layout.actions.iter().map(|term| term.name.as_str()),
    );
    for (index, term) in layout.observations.iter().enumerate() {
        let path = format!("observations[{index}]");
        let parts = Parts::of_observation(term);
        parts.check(&mut checks, &path);
    }
    for (index, term) in layout.actions.iter().enumerate() {
        let path = format!("actions[{index}]");
        Parts::of_action(term).check(&mut checks, &path);
        bounds(&mut checks, &path, term);
    }
    checks.finish()
}

/// What an observation and an action share.
struct Parts<'a> {
    size: u32,
    components: &'a [String],
    description: &'a str,
}

impl<'a> Parts<'a> {
    fn of_observation(term: &'a Observation) -> Self {
        Self {
            size: term.size,
            components: &term.components,
            description: &term.description,
        }
    }

    fn of_action(term: &'a Action) -> Self {
        Self {
            size: term.size,
            components: &term.components,
            description: &term.description,
        }
    }

    fn check(&self, checks: &mut Checks, path: &str) {
        checks.require(
            self.size > 0,
            format_args!("{path}.size"),
            "must be above 0",
        );
        // A size is a number from the file: compare it, never allocate by it.
        checks.require(
            usize::try_from(self.size).is_ok_and(|size| size == self.components.len()),
            format_args!("{path}.size"),
            "must be the number of components",
        );
        checks.not_empty(format_args!("{path}.description"), self.description);
        let mut seen = HashSet::new();
        for (index, name) in self.components.iter().enumerate() {
            let at = format_args!("{path}.components[{index}]");
            checks.not_empty(at, name);
            if !name.is_empty() {
                checks.require(
                    seen.insert(name.as_str()),
                    at,
                    "must be unique within its term",
                );
            }
        }
    }
}

/// `low` and `high` have a finite number per component, and `low` is below `high`.
fn bounds(checks: &mut Checks, path: &str, term: &Action) {
    let count = term.components.len();
    checks.require(
        term.low.len() == count,
        format_args!("{path}.low"),
        "must have one number per component",
    );
    checks.require(
        term.high.len() == count,
        format_args!("{path}.high"),
        "must have one number per component",
    );
    checks.finite(format_args!("{path}.low"), &term.low);
    checks.finite(format_args!("{path}.high"), &term.high);
    for (index, (low, high)) in term.low.iter().zip(&term.high).enumerate() {
        if low.is_finite() && high.is_finite() {
            checks.require(
                low < high,
                format_args!("{path}.low[{index}]"),
                "must be below high",
            );
        }
    }
}

/// A name that is safe as the start of a file name: `a-z`, `0-9`, `-`, `_`, not empty.
fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
}
