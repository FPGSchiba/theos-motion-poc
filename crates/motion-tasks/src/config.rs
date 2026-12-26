//! Reading the settings of a task, for every task: JSON from the factory or a whole training
//! config, with the full dotted key in every error.

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::TaskError;

/// The settings inside a whole training config: `[env.args.settings]`.
#[derive(Deserialize)]
struct Config<T> {
    env: ConfigEnv<T>,
}

#[derive(Deserialize)]
struct ConfigEnv<T> {
    args: ConfigArgs<T>,
}

#[derive(Deserialize)]
struct ConfigArgs<T> {
    settings: T,
}

/// A settings error for `key` with `message`.
#[must_use]
pub fn refuse(key: &str, message: String) -> TaskError {
    TaskError::Settings {
        key: key.to_owned(),
        message,
    }
}

/// The name between the backticks after `marker` in `text`, such as the field of
/// "missing field `fall`".
fn field_after(text: &str, marker: &str) -> Option<String> {
    let rest = &text[text.find(marker)? + marker.len()..];
    rest.find('`').map(|end| rest[..end].to_owned())
}

/// A settings error whose key is the full dotted path, also for a missing field, which
/// `serde_path_to_error` reports at its parent.
fn path_error(
    error: &serde_path_to_error::Error<impl std::fmt::Display>,
    prefix: &str,
) -> TaskError {
    let path = error.path().to_string();
    let mut key = path
        .strip_prefix(prefix)
        .unwrap_or(&path)
        .trim_start_matches('.')
        .to_owned();
    let message = error.inner().to_string();
    // An unknown field is already the last step of the path; a missing one is not.
    if let Some(field) = field_after(&message, "missing field `") {
        if !key.is_empty() {
            key.push('.');
        }
        key.push_str(&field);
    }
    TaskError::Settings { key, message }
}

/// Reads settings from the JSON text a factory gets.
///
/// # Errors
/// [`TaskError::Settings`] naming the key that is unknown, missing or malformed.
pub fn from_json<T: DeserializeOwned>(text: &str) -> Result<T, TaskError> {
    let mut json = serde_json::Deserializer::from_str(text);
    serde_path_to_error::deserialize(&mut json).map_err(|e| path_error(&e, ""))
}

/// Reads settings from a JSON value.
///
/// # Errors
/// [`TaskError::Settings`] naming the key that is unknown, missing or malformed.
pub fn from_value<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, TaskError> {
    serde_path_to_error::deserialize(value).map_err(|e| path_error(&e, ""))
}

/// Reads `[env.args.settings]` of a whole `config.toml`.
///
/// # Errors
/// [`TaskError::Settings`] naming the key that is unknown, missing or malformed.
pub fn from_training_config<T: DeserializeOwned>(text: &str) -> Result<T, TaskError> {
    let syntax = |e: toml::de::Error| refuse("", e.to_string());
    let toml = toml::de::Deserializer::parse(text).map_err(syntax)?;
    let config: Config<T> =
        serde_path_to_error::deserialize(toml).map_err(|e| path_error(&e, "env.args.settings"))?;
    Ok(config.env.args.settings)
}

/// The length of an episode in steps; `episode_seconds` must be a whole number of steps.
///
/// # Errors
/// [`TaskError::Settings`] naming `episode_seconds`.
pub fn episode_steps(episode_seconds: f64, steps_per_second: u32) -> Result<u32, TaskError> {
    let exact = episode_seconds * f64::from(steps_per_second);
    let steps = exact.round();
    let whole = (exact - steps).abs() < 1e-6 * steps.max(1.0);
    if !whole || steps < 1.0 || steps > f64::from(u32::MAX) {
        return Err(refuse(
            "episode_seconds",
            format!(
                "{episode_seconds} s is not a whole number of steps at {steps_per_second} steps per second"
            ),
        ));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be whole and within u32 above"
    )]
    Ok(steps as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Inner {
        b: f64,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Outer {
        a: Inner,
    }

    fn key_of(error: TaskError) -> String {
        match error {
            TaskError::Settings { key, .. } => key,
            other => panic!("not a settings error: {other}"),
        }
    }

    // AC: MP-10.1
    #[test]
    fn a_missing_nested_key_is_named_in_full() {
        let error = from_json::<Outer>(r#"{"a": {}}"#).expect_err("refused");
        assert_eq!(key_of(error), "a.b");
        let error = from_json::<Outer>(r#"{"a": {"b": 1, "c": 2}}"#).expect_err("refused");
        assert_eq!(key_of(error), "a.c");
    }

    // AC: MP-10.1
    #[test]
    fn a_value_is_read_like_its_text() {
        let value = serde_json::json!({"a": {}});
        assert_eq!(
            key_of(from_value::<Outer>(value).expect_err("refused")),
            "a.b"
        );
    }

    // AC: MP-10.1
    #[test]
    fn a_training_config_names_the_key_below_the_settings() {
        let error = from_training_config::<Outer>("[env.args.settings.a]\n").expect_err("refused");
        assert_eq!(key_of(error), "a.b");
        let ok = from_training_config::<Outer>("[env.args.settings.a]\nb = 1.5\n")
            .expect("a valid config");
        assert!((ok.a.b - 1.5).abs() < 1e-12);
    }

    // AC: MP-10.1
    #[test]
    fn an_episode_is_a_whole_number_of_steps() {
        assert_eq!(episode_steps(20.0, 60).expect("whole"), 1200);
        let error = episode_steps(20.01, 60).expect_err("refused");
        assert_eq!(key_of(error), "episode_seconds");
        assert!(episode_steps(0.0, 60).is_err());
    }
}
