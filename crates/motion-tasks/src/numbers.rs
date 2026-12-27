//! Small helpers for the numbers of a task, and checks on the buffers of an environment.

use motion_env::EnvError;

/// An `f64` as the `f32` of a scene file.
#[expect(
    clippy::cast_possible_truncation,
    reason = "f32 is the precision of a scene file"
)]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}

/// Checks that a buffer has the length a task needs.
///
/// # Errors
/// [`EnvError`] naming the task, the buffer and both lengths.
pub fn check_length(task: &str, what: &str, expected: usize, found: usize) -> Result<(), EnvError> {
    if expected == found {
        Ok(())
    } else {
        Err(EnvError::new(format!(
            "`{what}` has {found} numbers; the {task} task needs {expected}"
        )))
    }
}

/// Replaces every number that is not finite by 0; true when there was one.
pub fn make_finite(numbers: &mut [f32]) -> bool {
    let mut found = false;
    for x in numbers.iter_mut().filter(|x| !x.is_finite()) {
        *x = 0.0;
        found = true;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC: MP-10.1
    #[test]
    fn a_wrong_length_names_the_task() {
        let error = check_length("imitation", "action", 3, 2).expect_err("refused");
        assert_eq!(
            error.to_string(),
            "`action` has 2 numbers; the imitation task needs 3"
        );
        assert!(check_length("standing", "action", 3, 3).is_ok());
    }

    // AC: MP-10.1
    #[test]
    fn numbers_that_are_not_finite_become_zero() {
        let mut numbers = [1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -2.0];
        assert!(make_finite(&mut numbers));
        assert_eq!(numbers, [1.0, 0.0, 0.0, 0.0, -2.0]);
        assert!(!make_finite(&mut numbers));
    }
}
