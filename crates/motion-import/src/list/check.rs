//! The rules of the clip list (§5.5 of the phase spec): what a name, a file name and a path may
//! be, and which clips may share a file.

use super::lines::Lines;
use super::{ClipEntry, ClipList, ListError, VERSION};

/// What a clip file's name may hold.
fn is_name_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
}

/// What a file name on disk may hold.
fn is_file_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')
}

/// The suffix of a map file.
const MAP_SUFFIX: &str = ".map.ron";

/// The stem of the map file: `clips/accad-male2.map.ron` gives `accad-male2`.
pub(super) fn map_stem(map: &str) -> String {
    let file = map.rsplit('/').next().unwrap_or(map);
    file.strip_suffix(MAP_SUFFIX)
        .or_else(|| file.rsplit_once('.').map(|(stem, _)| stem))
        .unwrap_or(file)
        .to_owned()
}

/// A problem with one key: the key and what is wrong.
type Problem = (&'static str, String);

/// Checks the whole list.
pub(super) fn list(list: &ClipList, text: &str) -> Result<(), ListError> {
    let lines = Lines::new(text);
    if list.version != VERSION {
        return Err(ListError::Version {
            found: list.version,
            line: lines.key("version"),
        });
    }
    if let Err(reason) = relative_path(&list.body) {
        return Err(ListError::Key {
            clip: None,
            key: "body",
            reason,
            line: lines.key("body"),
        });
    }
    for (index, entry) in list.clips.iter().enumerate() {
        let earlier = list.clips[..index]
            .iter()
            .filter(|other| other.name == entry.name)
            .count();
        let start = lines.clip(&entry.name, earlier);
        if earlier > 0 {
            return Err(ListError::Duplicate {
                clip: entry.name.clone(),
                line: start,
            });
        }
        if let Some((key, reason)) = entry_problem(entry) {
            return Err(ListError::Key {
                clip: Some(entry.name.clone()),
                key,
                reason,
                line: start.map(|start| lines.clip_key(start, key)),
            });
        }
        for other in &list.clips[..index] {
            if let Some(reason) = clash(entry, other) {
                return Err(ListError::Clash {
                    clip: entry.name.clone(),
                    other: other.name.clone(),
                    reason,
                    line: start,
                });
            }
        }
    }
    Ok(())
}

/// The first rule `entry` breaks, in the order of its keys.
fn entry_problem(entry: &ClipEntry) -> Option<Problem> {
    name_problem(&entry.name)
        .map(|reason| ("name", reason))
        .or_else(|| text_problem("title", &entry.title))
        .or_else(|| text_problem("author", &entry.author))
        .or_else(|| url_problem(&entry.url))
        .or_else(|| text_problem("licence", &entry.licence))
        .or_else(|| sha_problem(&entry.sha256))
        .or_else(|| member_problem(entry.member.as_deref()))
        .or_else(|| unit_problem(entry.unit))
        .or_else(|| map_problem(&entry.map))
        .or_else(|| frames_problem(entry.first, entry.last))
        .or_else(|| heading_problem(entry))
}

fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() || !name.chars().all(is_name_char) {
        Some("a name has only a to z in lower case, digits and `_`".to_owned())
    } else if is_device_name(name) {
        Some("a Windows device name cannot be a file name".to_owned())
    } else {
        None
    }
}

/// Whether Windows takes `file` for a device (`CON`, `NUL`, `COM1` …), with any extension.
fn is_device_name(file: &str) -> bool {
    let stem = file.split('.').next().unwrap_or(file).to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|rest| rest.len() == 1 && rest.bytes().all(|b| b.is_ascii_digit()))
    };
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
}

fn text_problem(key: &'static str, text: &str) -> Option<Problem> {
    if text.trim().is_empty() {
        Some((key, "is empty".to_owned()))
    } else if text.chars().any(char::is_control) {
        Some((
            key,
            "has a line break or another control character".to_owned(),
        ))
    } else if text.trim() != text {
        Some((key, "has white space at its start or end".to_owned()))
    } else {
        None
    }
}

fn url_problem(url: &str) -> Option<Problem> {
    text_problem("url", url).or_else(|| {
        url.chars()
            .any(char::is_whitespace)
            .then(|| ("url", "has white space".to_owned()))
    })
}

fn sha_problem(sha: &str) -> Option<Problem> {
    (sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| ("sha256", "is not 64 hexadecimal digits".to_owned()))
}

fn member_problem(member: Option<&str>) -> Option<Problem> {
    let member = member?;
    if let Some(problem) = text_problem("member", member) {
        return Some(problem);
    }
    let folders = member.rsplit_once('/').map(|(folders, _)| folders);
    let file = member.rsplit('/').next().unwrap_or(member);
    let in_folder = folders
        .into_iter()
        .flat_map(|folders| folders.split('/'))
        .find_map(|folder| part_problem(folder).map(|reason| (folder, reason)));
    in_folder
        .or_else(|| file_name_problem(file).map(|reason| (file, reason)))
        .map(|(part, reason)| ("member", format!("`{part}`: {reason}")))
}

/// Why `file` cannot be the name of a BVH on disk.
fn file_name_problem(file: &str) -> Option<String> {
    part_problem(file).or_else(|| {
        file.rsplit_once('.')
            .is_none_or(|(_, extension)| extension != "bvh")
            .then(|| "a BVH file name ends in `.bvh`".to_owned())
    })
}

/// Why `part`, a folder or the file of a member's path, cannot be in the name of a file on disk.
fn part_problem(part: &str) -> Option<String> {
    if part.is_empty() || !part.chars().all(is_file_char) {
        Some("a file or folder name has only letters, digits, `.`, `_` and `-`".to_owned())
    } else if part.starts_with('.') {
        Some("a file or folder name does not start with a dot".to_owned())
    } else if is_device_name(part) {
        Some("a Windows device name cannot be a file or folder name".to_owned())
    } else {
        None
    }
}

fn unit_problem(unit: f64) -> Option<Problem> {
    (!(unit.is_finite() && unit > 0.0)).then(|| ("unit", "must be finite and above 0".to_owned()))
}

fn map_problem(map: &str) -> Option<Problem> {
    if let Err(reason) = relative_path(map) {
        return Some(("map", reason));
    }
    let file = map.rsplit('/').next().unwrap_or(map);
    let problem = if file.ends_with(MAP_SUFFIX) {
        stem_problem(&map_stem(map))
    } else {
        Some(format!("a map file name ends in `{MAP_SUFFIX}`"))
    };
    problem.map(|reason| ("map", reason))
}

/// Why `stem`, the name of the folder of a map's clips below `data/`, cannot be one.
fn stem_problem(stem: &str) -> Option<String> {
    if stem.is_empty() || !stem.chars().all(is_file_char) {
        Some("the part of the file name before `.map.ron` has only letters, digits, `.`, `_` and `-`".to_owned())
    } else if stem.starts_with('.') || stem.ends_with('.') {
        Some(
            "the part of the file name before `.map.ron` does not start or end with a dot"
                .to_owned(),
        )
    } else if stem.eq_ignore_ascii_case("clips") {
        Some("the part of the file name before `.map.ron` cannot be `clips`, which `data/clips` holds".to_owned())
    } else if stem.eq_ignore_ascii_case("LICENSES.md") {
        Some("the part of the file name before `.map.ron` cannot be `LICENSES.md`, which `data/` holds".to_owned())
    } else if is_device_name(stem) {
        Some("a Windows device name cannot be a folder name".to_owned())
    } else {
        None
    }
}

fn frames_problem(first: Option<usize>, last: Option<usize>) -> Option<Problem> {
    match (first, last) {
        (Some(first), Some(last)) if first >= last => Some((
            "first",
            format!(
                "frame {first} is not before the last frame {last}: a clip has at least 2 frames"
            ),
        )),
        _ => None,
    }
}

fn heading_problem(entry: &ClipEntry) -> Option<Problem> {
    match entry.play {
        crate::shape::Play::Once { heading } if !heading.is_finite() => {
            Some(("play", "the heading must be a finite number".to_owned()))
        }
        _ => None,
    }
}

/// Why `path` is not a plain path from the repo root written with `/`.
fn relative_path(path: &str) -> Result<(), String> {
    let bytes = path.as_bytes();
    if path.trim().is_empty() {
        Err("is empty".to_owned())
    } else if path.chars().any(char::is_control) {
        Err("has a line break or another control character".to_owned())
    } else if path.contains('\\') {
        Err("uses `\\`; write paths with `/`".to_owned())
    } else if path.starts_with('/')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
    {
        Err("is absolute; write it relative to the repo root".to_owned())
    } else if path.split('/').any(|part| part == "..") {
        Err("leaves the repo with `..`".to_owned())
    } else if path.split('/').any(|part| part.is_empty() || part == ".") {
        Err("has an empty or `.` part".to_owned())
    } else {
        Ok(())
    }
}

/// Why `later` and `earlier` cannot both be made, if they cannot: they write the same file with
/// different content or a different credit in its row, or files that Windows and macOS take for one.
fn clash(later: &ClipEntry, earlier: &ClipEntry) -> Option<String> {
    let (file, other_file) = (later.stored_file(), earlier.stored_file());
    if file == other_file {
        let differs = if later.url != earlier.url {
            "url"
        } else if !later.sha256.eq_ignore_ascii_case(&earlier.sha256) {
            "sha256"
        } else if later.member != earlier.member {
            "member"
        } else if later.title != earlier.title {
            "title"
        } else if later.author != earlier.author {
            "author"
        } else if !later.licence.eq_ignore_ascii_case(&earlier.licence) {
            "licence"
        } else {
            return None;
        };
        Some(format!(
            "both write `data/{file}` and its row in the licence table, but their `{differs}` differs"
        ))
    } else if file.to_lowercase() == other_file.to_lowercase() {
        Some(format!(
            "`data/{file}` and `data/{other_file}` differ only in case, which Windows and macOS do not tell apart"
        ))
    } else {
        None
    }
}
