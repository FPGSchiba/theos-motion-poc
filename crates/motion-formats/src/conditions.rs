//! The conditions of a measured value: a map from a name to a text or a number, which tells the
//! points of a sweep apart (`{"max_up_force": 300, "scene": "bumps-1"}`).
//!
//! Results and episode headers both hold conditions, and an episode is `MessagePack`. So the serde
//! code here is written by hand against the data model and does not depend on JSON: a value is
//! written as a bare string or number, and read from any string or number, an integer included.

use std::collections::BTreeMap;
use std::collections::btree_map::Iter;
use std::fmt;

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};

use crate::checks::Checks;

/// The value of one condition. A text and a number are different values: `"300"` is not `300`.
#[derive(Debug, Clone, PartialEq)]
pub enum ConditionValue {
    /// A text, such as a scene's name.
    Text(String),
    /// A number. A whole number in a file reads as the same number written with a point.
    Number(f64),
}

impl Serialize for ConditionValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Text(text) => serializer.serialize_str(text),
            Self::Number(number) => serializer.serialize_f64(*number),
        }
    }
}

impl<'de> Deserialize<'de> for ConditionValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ValueVisitor)
    }
}

struct ValueVisitor;

impl Visitor<'_> for ValueVisitor {
    type Value = ConditionValue;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a text or a number")
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(ConditionValue::Text(value.to_owned()))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
        Ok(ConditionValue::Text(value))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
        Ok(ConditionValue::Number(value))
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a condition is a number of f64; a whole number above 2^53 is rounded"
    )]
    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
        Ok(ConditionValue::Number(value as f64))
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a condition is a number of f64; a whole number above 2^53 is rounded"
    )]
    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
        Ok(ConditionValue::Number(value as f64))
    }
}

/// The conditions of one value: names with texts or numbers, in the order of the names.
///
/// Reading refuses a name given twice, where a map type would silently keep the last. The rules
/// of a value (names not empty, numbers finite) are checked by the format that holds it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conditions(BTreeMap<String, ConditionValue>);

impl Conditions {
    /// Conditions from a map.
    #[must_use]
    pub fn new(map: BTreeMap<String, ConditionValue>) -> Self {
        Self(map)
    }

    /// The value of the condition `name`, if there is one.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ConditionValue> {
        self.0.get(name)
    }

    /// The conditions in the order of their names.
    pub fn iter(&self) -> Iter<'_, String, ConditionValue> {
        self.0.iter()
    }

    /// Whether there is no condition.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Names are not empty and numbers are finite. The path of a problem is that of the whole map:
    /// a name from the file is not repeated in it.
    pub(crate) fn check(&self, checks: &mut Checks, path: impl fmt::Display + Copy) {
        checks.require(
            self.0.keys().all(|name| !name.is_empty()),
            path,
            "must not have an empty name",
        );
        checks.require(
            self.0
                .values()
                .all(|value| !matches!(value, ConditionValue::Number(n) if !n.is_finite())),
            path,
            "must hold finite numbers",
        );
    }
}

impl<'a> IntoIterator for &'a Conditions {
    type Item = (&'a String, &'a ConditionValue);
    type IntoIter = Iter<'a, String, ConditionValue>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Serialize for Conditions {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(&self.0)
    }
}

impl<'de> Deserialize<'de> for Conditions {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(MapVisitor)
    }
}

struct MapVisitor;

impl<'de> Visitor<'de> for MapVisitor {
    type Value = Conditions;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a map from names to texts or numbers")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
        let mut map = BTreeMap::new();
        while let Some((name, value)) = access.next_entry::<String, ConditionValue>()? {
            if map.insert(name, value).is_some() {
                return Err(de::Error::custom("a condition is given twice"));
            }
        }
        Ok(Conditions(map))
    }
}
