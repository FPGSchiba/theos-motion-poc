//! The names of the scenes of a sweep. They name files and tell the values apart, so each has to be
//! a file name on every system and unlike all others.

use std::collections::HashMap;

use crate::error::DriveError;

/// The `scene` of the values over all punches of the punch scene called `punch`.
pub(super) fn of_punches(punch: &str) -> String {
    format!("{punch}-starts")
}

/// Checks the `scenes`, each a name and the file it is in; `punch` is the name of the punch scene.
///
/// # Errors
/// [`DriveError::SceneName`], [`DriveError::SceneTwice`] and [`DriveError::SceneOfPunches`].
pub(super) fn check(scenes: &[(&str, &str)], punch: &str) -> Result<(), DriveError> {
    let taken = of_punches(punch);
    let mut seen: HashMap<String, &str> = HashMap::new();
    for &(scene, file) in scenes {
        if let Some(reason) = problem(scene) {
            return Err(DriveError::SceneName {
                scene: scene.to_owned(),
                file: file.to_owned(),
                reason,
            });
        }
        if scene == taken {
            return Err(DriveError::SceneOfPunches {
                scene: scene.to_owned(),
                file: file.to_owned(),
            });
        }
        // Windows and macOS do not tell the two cases of a letter apart in a file name.
        if let Some(first) = seen.insert(scene.to_lowercase(), file) {
            return Err(DriveError::SceneTwice {
                scene: scene.to_owned(),
                file: file.to_owned(),
                first: first.to_owned(),
            });
        }
    }
    Ok(())
}

/// Why `name` cannot start a file name on every system.
fn problem(name: &str) -> Option<&'static str> {
    let is_refused = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    if name.contains(is_refused) {
        Some(r#"it has a control character or one of / \ : * ? " < > |"#)
    } else if name.starts_with(['.', ' ']) || name.ends_with(['.', ' ']) {
        Some("it starts or ends with a dot or a space")
    } else if is_device(name) {
        Some("Windows takes it for a device")
    } else {
        None
    }
}

/// Whether Windows takes `name` for a device (`CON`, `NUL`, `COM1` …), with any extension.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let is_numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|rest| rest.len() == 1 && rest.bytes().all(|b| b.is_ascii_digit()))
    };
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || is_numbered("COM")
        || is_numbered("LPT")
}
