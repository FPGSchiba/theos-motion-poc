//! The licence rules of umbrella G8 (§5.5 of the phase spec): which clips may be used.

use crate::list::ClipEntry;

/// Why a clip's licence is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LicenceError {
    /// The id has an `NC` part.
    #[error("the licence is non-commercial (NC); only clips that allow commercial use may be used")]
    NonCommercial,
    /// The id has an `ND` part.
    #[error("the licence forbids derivatives (ND); a clip is retargeted, so it cannot be used")]
    NoDerivatives,
    /// The id is not on the list of allowed ids.
    #[error("the licence id is not one of CC0-1.0, CC-BY-3.0, CC-BY-4.0 and LicenseRef-Own")]
    Unknown,
    /// A name of the G8 list is in the id, title, author or address.
    #[error("{}", banned_message(name))]
    Banned {
        /// The name as the G8 list writes it.
        name: &'static str,
    },
}

fn banned_message(name: &str) -> String {
    if name == "CMU" {
        "CMU motion data needs Jann's confirmation of its terms first (umbrella G8)".to_owned()
    } else {
        format!("{name} is on the G8 list of data that is never used (umbrella G8)")
    }
}

/// Checks the licence of `entry` and gives the id as SPDX writes it.
///
/// An id with an `NC` or `ND` part is refused first, then the G8 names (in the id, title, author
/// and address), then every id that is not allowed.
///
/// # Errors
/// A [`LicenceError`] that says why the clip may not be used.
pub fn allowed(entry: &ClipEntry) -> Result<&'static str, LicenceError> {
    let parts = || entry.licence.split(|c: char| !c.is_alphanumeric());
    if parts().any(|part| part.eq_ignore_ascii_case("NC")) {
        return Err(LicenceError::NonCommercial);
    }
    if parts().any(|part| part.eq_ignore_ascii_case("ND")) {
        return Err(LicenceError::NoDerivatives);
    }
    let texts = [&entry.licence, &entry.title, &entry.author, &entry.url];
    if let Some(name) = texts.iter().find_map(|text| banned(text)) {
        return Err(LicenceError::Banned { name });
    }
    ALLOWED
        .iter()
        .find(|id| id.eq_ignore_ascii_case(&entry.licence))
        .copied()
        .ok_or(LicenceError::Unknown)
}

/// The ids that may be used, as SPDX writes them.
const ALLOWED: [&str; 4] = ["CC0-1.0", "CC-BY-3.0", "CC-BY-4.0", "LicenseRef-Own"];

/// G8 names that are refused wherever they stand in a text: `(needle in lower case, name)`.
const SUBSTRINGS: [(&str, &str); 5] = [
    ("lafan", "LAFAN1"),
    ("bandai", "Bandai Namco"),
    ("mixamo", "Mixamo"),
    ("actorcore", "ActorCore"),
    ("hiphi", "HiPHI"),
];

/// G8 names that are refused only as a whole word, since they are short: `(word, name)`.
const WORDS: [(&str, &str); 2] = [("amass", "AMASS"), ("cmu", "CMU")];

/// The first G8 name in `text`, without regard to case. Words end at anything but letters and
/// digits.
fn banned(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    if let Some((_, name)) = SUBSTRINGS.iter().find(|(needle, _)| lower.contains(needle)) {
        return Some(name);
    }
    lower
        .split(|c: char| !c.is_alphanumeric())
        .find_map(|word| {
            WORDS
                .iter()
                .find(|(w, _)| *w == word)
                .map(|(_, name)| *name)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Play;

    fn entry(licence: &str, title: &str, author: &str, url: &str) -> ClipEntry {
        ClipEntry {
            name: "walk".to_owned(),
            title: title.to_owned(),
            author: author.to_owned(),
            url: url.to_owned(),
            licence: licence.to_owned(),
            sha256: "0".repeat(64),
            member: None,
            unit: 1.0,
            map: "clips/a.map.ron".to_owned(),
            first: None,
            last: None,
            play: Play::Cycle,
        }
    }

    fn plain(licence: &str) -> ClipEntry {
        entry(licence, "Walk", "Somebody", "https://example.org/a.zip")
    }

    // AC: MP-03.4
    #[test]
    fn every_allowed_id_passes_in_any_case_and_comes_back_as_spdx_writes_it() {
        for id in ["CC0-1.0", "CC-BY-3.0", "CC-BY-4.0", "LicenseRef-Own"] {
            assert_eq!(allowed(&plain(id)), Ok(id));
            assert_eq!(allowed(&plain(&id.to_ascii_lowercase())), Ok(id));
            assert_eq!(allowed(&plain(&id.to_ascii_uppercase())), Ok(id));
        }
    }

    // AC: MP-03.4
    #[test]
    fn non_commercial_and_no_derivatives_ids_have_their_own_errors() {
        for id in ["CC-BY-NC-4.0", "CC-BY-NC-SA-3.0", "cc-by-nc-nd-4.0"] {
            assert_eq!(
                allowed(&plain(id)),
                Err(LicenceError::NonCommercial),
                "{id}"
            );
        }
        for id in ["cc-by-nd-4.0", "CC-BY-ND-3.0"] {
            assert_eq!(
                allowed(&plain(id)),
                Err(LicenceError::NoDerivatives),
                "{id}"
            );
        }
    }

    // AC: MP-03.4
    #[test]
    fn unknown_and_empty_ids_are_refused() {
        for id in ["MIT", "", "CC-BY-2.0", "CC0", " CC0-1.0"] {
            assert_eq!(allowed(&plain(id)), Err(LicenceError::Unknown), "{id:?}");
        }
    }

    // AC: MP-03.4
    #[test]
    fn each_g8_name_is_refused_in_the_id_title_author_and_address() {
        let names = [
            ("LAFAN1", "lafan1"),
            ("Bandai Namco", "Bandai-Namco"),
            ("Mixamo", "MIXAMO"),
            ("ActorCore", "actorcore"),
            ("HiPHI", "hiphi"),
            ("AMASS", "amass"),
            ("CMU", "cmu"),
        ];
        for (name, word) in names {
            let at = |e: ClipEntry| assert_eq!(allowed(&e), Err(LicenceError::Banned { name }));
            at(plain(&format!("LicenseRef-{word}")));
            at(entry(
                "CC0-1.0",
                &format!("The {word} set"),
                "A",
                "https://x.org",
            ));
            at(entry(
                "CC0-1.0",
                "T",
                &format!("{word} team"),
                "https://x.org",
            ));
            at(entry(
                "CC0-1.0",
                "T",
                "A",
                &format!("https://{word}.org/a.zip"),
            ));
        }
    }

    // AC: MP-03.4
    #[test]
    fn a_word_that_only_contains_amass_or_cmu_is_not_a_g8_name() {
        assert_eq!(
            allowed(&entry(
                "CC0-1.0",
                "Amassed steps",
                "Cmuller",
                "https://x.org/cmus"
            )),
            Ok("CC0-1.0")
        );
    }

    // AC: MP-03.4
    #[test]
    fn nc_is_refused_before_a_g8_name_and_a_g8_name_before_an_unknown_id() {
        let e = entry("CC-BY-NC-4.0", "Mixamo walk", "A", "https://x.org");
        assert_eq!(allowed(&e), Err(LicenceError::NonCommercial));
        let e = entry("MIT", "Mixamo walk", "A", "https://x.org");
        assert_eq!(allowed(&e), Err(LicenceError::Banned { name: "Mixamo" }));
    }

    // AC: MP-03.4
    #[test]
    fn the_messages_say_why() {
        assert!(
            LicenceError::NonCommercial
                .to_string()
                .contains("non-commercial")
        );
        assert!(
            LicenceError::NoDerivatives
                .to_string()
                .contains("derivatives")
        );
        let cmu = LicenceError::Banned { name: "CMU" }.to_string();
        assert!(cmu.contains("confirmation"), "{cmu}");
        let other = LicenceError::Banned { name: "Mixamo" }.to_string();
        assert!(other.contains("Mixamo") && other.contains("G8"), "{other}");
    }
}
