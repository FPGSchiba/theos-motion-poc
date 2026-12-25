//! The names of scenes that name files. A scene's name becomes the name of an episode file or of a
//! report, so it has to be a file name on every system and unlike all others.

use std::collections::HashMap;

/// Why the name of a scene cannot name a file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SceneNameError {
    /// The name is no file name on some system.
    #[error(
        "the name `{scene}` of the scene in {file} cannot be a file name, which the files of a run \
         are named after: {reason}"
    )]
    Invalid {
        /// The scene's name.
        scene: String,
        /// Where the scene is from, as its caller names it.
        file: String,
        /// What is wrong with the name.
        reason: &'static str,
    },
    /// Two scenes have one name, apart from upper and lower case.
    #[error(
        "the scene `{scene}` in {file} has the name of the one in {first}, apart from upper and \
         lower case: every scene needs a name of its own"
    )]
    Twice {
        /// The later scene's name.
        scene: String,
        /// Where it is from.
        file: String,
        /// Where the scene that came first is from.
        first: String,
    },
}

/// Checks the `scenes`, each a name and the place it is from, in order.
///
/// A name has to be a plain file name on Windows, macOS and Linux (no separator or reserved
/// character, no device name, no dot or space at its ends), and no two names may be equal but for
/// case, since Windows and macOS do not tell those apart in a file name.
///
/// # Errors
/// [`SceneNameError`] for the first scene that fails, naming it.
pub fn check_scene_names(scenes: &[(&str, &str)]) -> Result<(), SceneNameError> {
    let mut seen: HashMap<String, &str> = HashMap::new();
    for &(scene, file) in scenes {
        if let Some(reason) = problem(scene) {
            return Err(SceneNameError::Invalid {
                scene: scene.to_owned(),
                file: file.to_owned(),
                reason,
            });
        }
        if let Some(first) = seen.insert(scene.to_lowercase(), file) {
            return Err(SceneNameError::Twice {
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
    if name.is_empty() {
        Some("it is empty")
    } else if name.contains(is_refused) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_pass() {
        assert!(check_scene_names(&[("walk", "a"), ("Punch-2", "b")]).is_ok());
    }

    #[test]
    fn names_that_are_no_file_names_are_refused_and_named() {
        for bad in [
            "../x", "a/b", r"a\b", "..", ".x", "x.", "x ", "CON", "nul.txt", "COM1", "a:b", "",
        ] {
            let error = check_scene_names(&[("ok", "f"), (bad, "g.scene.ron")])
                .expect_err("not a file name");
            assert!(matches!(error, SceneNameError::Invalid { .. }), "{bad}");
            let text = error.to_string();
            assert!(text.contains(bad) && text.contains("g.scene.ron"), "{text}");
        }
    }

    #[test]
    fn names_equal_but_for_case_are_refused() {
        let error = check_scene_names(&[("walk", "a"), ("Walk", "b")]).expect_err("twice");
        assert_eq!(
            error,
            SceneNameError::Twice {
                scene: "Walk".to_owned(),
                file: "b".to_owned(),
                first: "a".to_owned()
            }
        );
    }
}
