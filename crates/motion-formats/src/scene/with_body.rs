//! The rules of a scene that need its body: the parts it shoves exist.

use super::Scene;
use crate::body::Body;
use crate::checks::Checks;
use crate::error::FormatError;

/// Checks that every shoved part of `scene` is a part of `body`. It does not repeat the rules of
/// [`super::validate`], and it does not check that `body` is the file the scene names: the caller
/// loaded it from there.
///
/// # Errors
/// [`FormatError::Invalid`] with one problem per shove on a part the body does not have.
pub fn check_with_body(scene: &Scene, body: &Body) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    for (index, shove) in scene.shoves.iter().flatten().enumerate() {
        checks.require(
            body.part_index(&shove.part).is_some(),
            format_args!("shoves[{index}].part"),
            "must be a part of the body",
        );
    }
    checks.finish()
}
