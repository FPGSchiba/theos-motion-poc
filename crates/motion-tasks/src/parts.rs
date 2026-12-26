//! Finding parts of a body by role, and reading a body file, for every task.

use std::path::Path;

use motion_formats::body::{self, Body, Role};

use crate::TaskError;

/// The places of the parts with `role`, in body order.
#[must_use]
pub fn with_role(body: &Body, role: Role) -> Vec<usize> {
    body.parts
        .iter()
        .enumerate()
        .filter(|(_, part)| {
            part.roles
                .as_ref()
                .is_some_and(|roles| roles.contains(&role))
        })
        .map(|(place, _)| place)
        .collect()
}

/// The place of the first part with `role`; `name` is the role's name for the error.
///
/// # Errors
/// [`TaskError::Observe`] when no part has the role.
pub fn first_with_role(body: &Body, role: Role, name: &str) -> Result<usize, TaskError> {
    with_role(body, role)
        .first()
        .copied()
        .ok_or_else(|| TaskError::Observe {
            part: String::new(),
            message: format!("the body has no part with the role {name}"),
        })
}

/// Reads and checks the body file at `path`; returns its text (for a hash) and the body.
///
/// # Errors
/// [`TaskError::Read`] when the file cannot be read, [`TaskError::Body`] when it is not valid.
pub fn read_body(path: &Path) -> Result<(String, Body), TaskError> {
    let text = std::fs::read_to_string(path).map_err(|source| TaskError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    match body::load(&text) {
        Ok(body) => Ok((text, body)),
        Err(source) => Err(TaskError::Body {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HUMAN: &str = include_str!("../../../bodies/human.body.ron");

    // AC: MP-10.1
    #[test]
    fn the_human_has_two_feet_and_two_strikers() {
        let human = body::load(HUMAN).expect("the human body loads");
        assert_eq!(with_role(&human, Role::Foot).len(), 2);
        assert_eq!(with_role(&human, Role::Striker).len(), 2);
        assert_eq!(
            first_with_role(&human, Role::Pelvis, "Pelvis").expect("a pelvis"),
            human.pelvis().expect("a pelvis")
        );
    }

    // AC: MP-10.1
    #[test]
    fn a_missing_file_names_the_path() {
        let error = read_body(Path::new("no/such.body.ron")).expect_err("refused");
        assert!(error.to_string().contains("no/such.body.ron"), "{error}");
    }
}
