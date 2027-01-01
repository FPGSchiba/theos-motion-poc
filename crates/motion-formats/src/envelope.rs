//! The two keys every file starts with, `format` and `version`, as types.
//!
//! A format struct begins with `pub format: FormatName<Self>, pub version: FormatVersion<Self>`.
//! Both write the constants of the [`Format`] implementation and accept nothing else, so a value
//! built in code and a file loaded from disk can never disagree about what they are.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};

use crate::error::FormatError;

/// A file format of this crate.
pub trait Format {
    /// The value of the `format` key, such as `"body"`.
    const NAME: &'static str;
    /// The value of the `version` key.
    const VERSION: u32;
    /// The oldest version still read; a format that does not say so reads only its own. A file
    /// is always written as [`Format::VERSION`].
    const OLDEST: u32 = Self::VERSION;
    /// The name of the Rust type, which RON accepts in front of the value: `Body(…)`.
    const TYPE_NAME: &'static str;
}

macro_rules! marker {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        pub struct $name<F>(PhantomData<fn() -> F>);

        impl<F> Clone for $name<F> {
            fn clone(&self) -> Self {
                *self
            }
        }
        impl<F> Copy for $name<F> {}
        impl<F> Default for $name<F> {
            fn default() -> Self {
                Self(PhantomData)
            }
        }
        impl<F> PartialEq for $name<F> {
            fn eq(&self, _: &Self) -> bool {
                true
            }
        }
        impl<F> Eq for $name<F> {}
        impl<F> fmt::Debug for $name<F> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($name))
            }
        }
    };
}

marker! {
    /// The `format` key of format `F`: writes `F::NAME` and accepts only that.
    FormatName
}
marker! {
    /// The `version` key of format `F`: writes `F::VERSION` and accepts `F::OLDEST` to `F::VERSION`.
    FormatVersion
}

impl<F: Format> Serialize for FormatName<F> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(F::NAME)
    }
}

impl<'de, F: Format> Deserialize<'de> for FormatName<F> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Expect<F>(PhantomData<fn() -> F>);
        impl<F: Format> Visitor<'_> for Expect<F> {
            type Value = FormatName<F>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "the format name `{}`", F::NAME)
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                if value == F::NAME {
                    Ok(FormatName::default())
                } else {
                    Err(E::custom(format!("expected the format name `{}`", F::NAME)))
                }
            }
        }
        deserializer.deserialize_str(Expect(PhantomData))
    }
}

impl<F: Format> Serialize for FormatVersion<F> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u32(F::VERSION)
    }
}

impl<'de, F: Format> Deserialize<'de> for FormatVersion<F> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let version = u32::deserialize(deserializer)?;
        if (F::OLDEST..=F::VERSION).contains(&version) {
            Ok(Self::default())
        } else {
            Err(de::Error::custom(format!(
                "version {version} of `{}` is not supported, only {}",
                F::NAME,
                versions_read::<F>()
            )))
        }
    }
}

/// The versions of `F` that are read, as words: `version 1` or `versions 2 to 3`.
pub(crate) fn versions_read<F: Format>() -> String {
    if F::OLDEST == F::VERSION {
        format!("version {}", F::VERSION)
    } else {
        format!("versions {} to {}", F::OLDEST, F::VERSION)
    }
}

/// The `format` and `version` of a file, read before anything else. Other keys are skipped.
///
/// It is read through `deserialize_struct`, named after `F`, so that RON accepts both `(…)` and
/// `Name(…)`.
#[derive(Debug)]
pub(crate) struct Envelope<F> {
    format: String,
    version: u32,
    kind: PhantomData<fn() -> F>,
}

impl<F: Format> Envelope<F> {
    /// Refuses a file that is of another format or of a version this build does not read.
    pub(crate) fn check(&self) -> Result<(), FormatError> {
        if self.format != F::NAME {
            return Err(FormatError::WrongFormat { expected: F::NAME });
        }
        if !(F::OLDEST..=F::VERSION).contains(&self.version) {
            return Err(FormatError::UnsupportedVersion {
                format: F::NAME,
                version: self.version,
            });
        }
        Ok(())
    }
}

impl<'de, F: Format> Deserialize<'de> for Envelope<F> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_struct(
            F::TYPE_NAME,
            &["format", "version"],
            EnvelopeVisitor(PhantomData),
        )
    }
}

struct EnvelopeVisitor<F>(PhantomData<fn() -> F>);

impl<'de, F> Visitor<'de> for EnvelopeVisitor<F> {
    type Value = Envelope<F>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a struct with the keys `format` and `version`")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Envelope<F>, A::Error> {
        let mut format: Option<String> = None;
        let mut version: Option<u32> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "format" if format.is_some() => return Err(de::Error::duplicate_field("format")),
                "format" => format = Some(map.next_value()?),
                "version" if version.is_some() => {
                    return Err(de::Error::duplicate_field("version"));
                }
                "version" => version = Some(map.next_value()?),
                _ => {
                    map.next_value::<de::IgnoredAny>()?;
                }
            }
        }
        Ok(Envelope {
            format: format.ok_or_else(|| de::Error::missing_field("format"))?,
            version: version.ok_or_else(|| de::Error::missing_field("version"))?,
            kind: PhantomData,
        })
    }
}
