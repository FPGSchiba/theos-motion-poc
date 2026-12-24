//! A small format for the tests of the shared code. Synthetic: it exists only in tests.

use serde::{Deserialize, Serialize};

use crate::{Format, FormatName, FormatVersion};

/// One float, an optional vector and an enum with a struct variant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub format: FormatName<Self>,
    pub version: FormatVersion<Self>,
    pub x: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<[f32; 3]>,
    pub kind: Kind,
}

/// The enum of [`Sample`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Kind {
    Plain,
    Round { radius: f32 },
}

impl Format for Sample {
    const NAME: &'static str = "sample";
    const VERSION: u32 = 1;
    const TYPE_NAME: &'static str = "Sample";
}

impl Sample {
    pub fn new(x: f32, v: Option<[f32; 3]>, kind: Kind) -> Self {
        Self {
            format: FormatName::default(),
            version: FormatVersion::default(),
            x,
            v,
            kind,
        }
    }
}
