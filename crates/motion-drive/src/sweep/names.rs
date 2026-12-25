//! The names of the scenes of a sweep. They name files and tell the values apart, so each has to be
//! a file name on every system and unlike all others.

use crate::error::DriveError;

/// The `scene` of the values over all punches of the punch scene called `punch`.
pub(super) fn of_punches(punch: &str) -> String {
    format!("{punch}-starts")
}

/// Checks the `scenes`, each a name and the file it is in; `punch` is the name of the punch scene.
///
/// # Errors
/// [`DriveError::SceneName`] (the rules of [`motion_metrics::check_scene_names`]) and
/// [`DriveError::SceneOfPunches`].
pub(super) fn check(scenes: &[(&str, &str)], punch: &str) -> Result<(), DriveError> {
    motion_metrics::check_scene_names(scenes)?;
    let taken = of_punches(punch);
    match scenes.iter().find(|&&(scene, _)| scene == taken) {
        Some(&(scene, file)) => Err(DriveError::SceneOfPunches {
            scene: scene.to_owned(),
            file: file.to_owned(),
        }),
        None => Ok(()),
    }
}
