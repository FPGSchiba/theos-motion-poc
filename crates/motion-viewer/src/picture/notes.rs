//! The notes about what is not shown, one for each part and kind of thing (decision 7).

use std::collections::HashSet;

/// What a note is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Body,
    Ghost,
    HelperForce,
    Contacts,
    HelperShare,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Body => "body",
            Kind::Ghost => "ghost",
            Kind::HelperForce => "helper force",
            Kind::Contacts => "contacts",
            Kind::HelperShare => "helper share",
        }
    }
}

/// The notes of a picture, and which ones were made before. A flickering part makes one note.
#[derive(Debug, Default)]
pub(super) struct Notes {
    seen: HashSet<(Kind, usize)>,
    fresh: Vec<String>,
}

impl Notes {
    /// Notes that the part `index`, called `name`, is not finite at `step`, unless it was before.
    pub(super) fn not_finite(&mut self, kind: Kind, index: usize, name: &str, step: i64) {
        if self.seen.insert((kind, index)) {
            self.fresh.push(format!(
                "{} `{name}`: not finite from step {step}",
                kind.label()
            ));
        }
    }

    /// The notes made since the last call.
    pub(super) fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.fresh)
    }
}
