//! Tests of the clip list. The lists here are synthetic: no real download, no motion.

use std::fmt::Write as _;

use super::*;

const SHA: &str = "f30dc56f8557d4b9f1bd6b8b0c4218c076471de0a9c1a20f3bc4a8b776cc14b1";

/// One entry as RON; `over` replaces the value of a key, and an empty value leaves the key out.
fn entry(over: &[(&str, &str)]) -> String {
    let defaults = [
        ("name", "\"walk\"".to_owned()),
        ("title", "\"Male2 walk\"".to_owned()),
        ("author", "\"ACCAD\"".to_owned()),
        ("url", "\"https://example.org/Male2_bvh.zip\"".to_owned()),
        ("licence", "\"CC-BY-3.0\"".to_owned()),
        ("sha256", format!("\"{SHA}\"")),
        ("member", "\"Male2_B3_Walk.bvh\"".to_owned()),
        ("unit", "0.01".to_owned()),
        ("map", "\"clips/accad-male2.map.ron\"".to_owned()),
        ("first", "46".to_owned()),
        ("last", "169".to_owned()),
        ("play", "Cycle".to_owned()),
    ];
    let mut text = String::from("        (\n");
    for (key, value) in defaults {
        let value = over
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(value, |(_, v)| (*v).to_owned());
        if !value.is_empty() {
            let _ = writeln!(text, "            {key}: {value},");
        }
    }
    text.push_str("        ),\n");
    text
}

fn list_of(version: u32, body: &str, entries: &[String]) -> String {
    format!(
        "(\n    version: {version},\n    body: \"{body}\",\n    clips: [\n{}    ],\n)\n",
        entries.concat()
    )
}

fn one(over: &[(&str, &str)]) -> String {
    list_of(1, "bodies/human.body.ron", &[entry(over)])
}

fn second() -> String {
    entry(&[
        ("name", "\"cross_right\""),
        ("member", "\"Male2_E4_CrossRight.bvh\""),
        ("first", ""),
        ("last", ""),
        ("play", "Once(heading: 90.0)"),
    ])
}

fn two(over: &[(&str, &str)]) -> String {
    list_of(
        1,
        "bodies/human.body.ron",
        &[entry(&[]), entry_named("other", over)],
    )
}

fn entry_named(name: &str, over: &[(&str, &str)]) -> String {
    let name = format!("\"{name}\"");
    let mut all = vec![("name", name.as_str())];
    all.extend_from_slice(over);
    entry(&all)
}

fn key_error(text: &str) -> (Option<String>, &'static str, Option<usize>, String) {
    match ClipList::load(text) {
        Err(ListError::Key {
            clip,
            key,
            line,
            reason,
        }) => (clip, key, line, reason),
        other => panic!("expected a key error, got {other:?}\n{text}"),
    }
}

#[test]
fn a_list_loads_with_every_key() {
    let text = list_of(1, "bodies/human.body.ron", &[entry(&[]), second()]);
    let list = ClipList::load(&text).expect("loads");
    assert_eq!(list.version, 1);
    assert_eq!(list.body, "bodies/human.body.ron");
    assert_eq!(list.clips.len(), 2);
    let walk = &list.clips[0];
    assert_eq!(walk.name, "walk");
    assert_eq!(walk.member.as_deref(), Some("Male2_B3_Walk.bvh"));
    assert_eq!((walk.first, walk.last), (Some(46), Some(169)));
    assert!((walk.unit - 0.01).abs() < 1e-12);
    assert_eq!(walk.play, Play::Cycle);
    let cross = &list.clips[1];
    assert_eq!((cross.first, cross.last), (None, None));
    assert_eq!(cross.play, Play::Once { heading: 90.0 });
}

#[test]
fn an_empty_list_of_clips_loads() {
    let text = list_of(1, "bodies/human.body.ron", &[]);
    assert_eq!(ClipList::load(&text).expect("loads").clips.len(), 0);
}

#[test]
fn crlf_and_a_byte_order_mark_load() {
    let text = format!("\u{feff}{}", one(&[]).replace('\n', "\r\n"));
    assert!(ClipList::load(&text).is_ok());
}

#[test]
fn stored_and_clip_files_follow_the_map_and_the_member() {
    let text = list_of(
        1,
        "bodies/human.body.ron",
        &[
            entry(&[]),
            entry_named("plain", &[("member", "")]),
            entry_named("deep", &[("member", "\"a/b/X.bvh\"")]),
        ],
    );
    let list = ClipList::load(&text).expect("loads");
    assert_eq!(list.clips[0].stored_file(), "accad-male2/Male2_B3_Walk.bvh");
    assert_eq!(list.clips[0].clip_file(), "clips/walk.clip.json");
    assert_eq!(list.clips[1].stored_file(), "accad-male2/plain.bvh");
    assert_eq!(list.clips[1].clip_file(), "clips/plain.clip.json");
    assert_eq!(list.clips[2].stored_file(), "accad-male2/a_b_X.bvh");
}

#[test]
fn every_rule_has_a_refusal_that_names_the_clip_and_the_key() {
    let cases: &[(&str, &str, &str)] = &[
        ("name", "\"Walk\"", "name"),
        ("name", "\"a b\"", "name"),
        ("name", "\"\"", "name"),
        ("name", "\"a-b\"", "name"),
        ("name", "\"con\"", "name"),
        ("name", "\"com1\"", "name"),
        ("title", "\"\"", "title"),
        ("title", "\"  \"", "title"),
        ("title", "\"a\\nb\"", "title"),
        ("author", "\"\"", "author"),
        ("author", "\"a\\r\"", "author"),
        ("url", "\"\"", "url"),
        ("url", "\"https://a b\"", "url"),
        ("url", "\"https://a\\tb\"", "url"),
        ("licence", "\"\"", "licence"),
        ("sha256", "\"abc\"", "sha256"),
        (
            "sha256",
            "\"g0dc56f8557d4b9f1bd6b8b0c4218c076471de0a9c1a20f3bc4a8b776cc14b1a\"",
            "sha256",
        ),
        ("member", "\"a b.bvh\"", "member"),
        ("member", "\".hidden.bvh\"", "member"),
        ("member", "\"x.txt\"", "member"),
        ("member", "\"x.BVH\"", "member"),
        ("member", "\"dir/\"", "member"),
        ("member", "\"\"", "member"),
        ("member", "\".bvh\"", "member"),
        ("member", "\"NUL.bvh\"", "member"),
        ("member", "\"com1.take.bvh\"", "member"),
        ("member", "\"a\\\\b.bvh\"", "member"),
        ("member", "\"../x.bvh\"", "member"),
        ("member", "\"a/../x.bvh\"", "member"),
        ("member", "\"./x.bvh\"", "member"),
        ("member", "\"/x.bvh\"", "member"),
        ("member", "\"a//x.bvh\"", "member"),
        ("member", "\"a\\\\b/x.bvh\"", "member"),
        ("member", "\"a b/x.bvh\"", "member"),
        ("member", "\".a/x.bvh\"", "member"),
        ("member", "\"NUL/x.bvh\"", "member"),
        ("member", "\"\u{fc}.bvh\"", "member"),
        ("unit", "0.0", "unit"),
        ("unit", "-1.0", "unit"),
        ("unit", "inf", "unit"),
        ("unit", "NaN", "unit"),
        ("map", "\"\"", "map"),
        ("map", "\"/abs/x.map.ron\"", "map"),
        ("map", "\"C:/x.map.ron\"", "map"),
        ("map", "\"a/../x.map.ron\"", "map"),
        ("map", "\"a//x.map.ron\"", "map"),
        ("map", "\"./x.map.ron\"", "map"),
        ("map", "\"a\\\\x.map.ron\"", "map"),
        ("map", "\"clips/clips.map.ron\"", "map"),
        ("map", "\"clips/Clips.map.ron\"", "map"),
        ("map", "\"clips/a b.map.ron\"", "map"),
        ("map", "\"clips/.a.map.ron\"", "map"),
        ("map", "\"clips/x.ron\"", "map"),
        ("map", "\"clips/.map.ron\"", "map"),
        ("map", "\"clips/aux.map.ron\"", "map"),
        ("first", "10", "first"),
        ("play", "Once(heading: inf)", "play"),
    ];
    for (key, value, expected) in cases {
        let over: Vec<(&str, &str)> = if *key == "first" {
            vec![("first", value), ("last", "5")]
        } else {
            vec![(key, value)]
        };
        let (clip, found, line, reason) = key_error(&one(&over));
        let text = ClipList::load(&one(&over))
            .expect_err("refused")
            .to_string();
        assert_eq!(found, *expected, "{key} = {value}");
        // The name itself is refused under its own name; the others name the clip.
        let named = if *key == "name" {
            value.trim_matches('"').to_owned()
        } else {
            "walk".to_owned()
        };
        assert_eq!(clip.as_deref(), Some(named.as_str()), "{key} = {value}");
        assert!(line.is_some(), "{key} = {value}: no line");
        assert!(text.contains(expected) && text.contains(&named), "{text}");
        assert_ne!(reason, "");
    }
}

#[test]
fn a_key_error_names_the_line_of_the_key_of_the_right_clip() {
    let text = two(&[("url", "\"\"")]);
    let (clip, key, line, _) = key_error(&text);
    assert_eq!((clip.as_deref(), key), (Some("other"), "url"));
    let expected = text
        .lines()
        .enumerate()
        .filter(|(_, l)| l.contains("url:"))
        .map(|(i, _)| i + 1)
        .nth(1);
    assert_eq!(line, expected);
}

#[test]
fn the_keys_of_the_list_itself_are_refused_without_a_clip() {
    for body in ["../x.ron", "/x.ron", "a\\\\b.ron", ""] {
        let text = list_of(1, body, &[entry(&[])]);
        let (clip, key, line, _) = key_error(&text);
        assert_eq!((clip, key), (None, "body"), "{body:?}");
        assert_eq!(line, Some(3), "{body:?}");
    }
    let text = list_of(2, "bodies/human.body.ron", &[]);
    assert_eq!(
        ClipList::load(&text),
        Err(ListError::Version {
            found: 2,
            line: Some(2)
        })
    );
}

#[test]
fn an_unknown_key_names_its_line() {
    let text = one(&[]).replace("unit: 0.01,", "unit: 0.01,\n            colour: 1,");
    let line = text
        .lines()
        .position(|l| l.contains("colour"))
        .map(|i| i + 1);
    match ClipList::load(&text) {
        Err(ListError::File(error)) => {
            assert_eq!(error.line, line, "{error}");
            assert!(error.to_string().contains("colour"), "{error}");
        }
        other => panic!("expected a file error, got {other:?}"),
    }
}

#[test]
fn a_clip_listed_twice_is_refused_at_the_second_entry() {
    let text = list_of(
        1,
        "bodies/human.body.ron",
        &[entry(&[]), entry(&[("member", "\"Other.bvh\"")])],
    );
    match ClipList::load(&text) {
        Err(ListError::Duplicate { clip, line }) => {
            assert_eq!(clip, "walk");
            let second = text
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains("name:"))
                .nth(1);
            assert_eq!(line, second.map(|(i, _)| i + 1));
        }
        other => panic!("expected a duplicate, got {other:?}"),
    }
}

#[test]
fn two_clips_from_one_file_are_fine_when_they_agree() {
    let text = two(&[("first", "0"), ("last", "10")]);
    assert!(ClipList::load(&text).is_ok());
}

#[test]
fn the_same_stored_file_with_another_download_or_credit_is_refused() {
    let other_hash = "\"0000000000000000000000000000000000000000000000000000000000000000\"";
    for (key, value) in [
        ("url", "\"https://example.org/other.zip\""),
        ("sha256", other_hash),
        ("title", "\"Another walk\""),
        ("author", "\"Somebody\""),
        ("licence", "\"CC0-1.0\""),
    ] {
        match ClipList::load(&two(&[(key, value)])) {
            Err(ListError::Clash {
                clip,
                other,
                reason,
                line,
            }) => {
                assert_eq!((clip.as_str(), other.as_str()), ("other", "walk"));
                assert!(reason.contains(key), "{reason}");
                assert!(line.is_some());
            }
            other => panic!("{key}: expected a clash, got {other:?}"),
        }
    }
}

#[test]
fn a_hash_or_a_licence_in_another_case_is_the_same() {
    assert!(ClipList::load(&two(&[("licence", "\"cc-by-3.0\"")])).is_ok());
    let upper = format!("\"{}\"", SHA.to_ascii_uppercase());
    assert!(ClipList::load(&two(&[("sha256", &upper)])).is_ok());
}

#[test]
fn files_that_differ_only_in_case_are_refused_as_if_equal() {
    for member in ["\"male2_b3_walk.bvh\"", "\"MALE2_B3_WALK.bvh\""] {
        assert!(
            matches!(
                ClipList::load(&two(&[("member", member)])),
                Err(ListError::Clash { .. })
            ),
            "{member}"
        );
    }
    let map = ("map", "\"clips/Accad-Male2.map.ron\"");
    assert!(matches!(
        ClipList::load(&two(&[map])),
        Err(ListError::Clash { .. })
    ));
}

#[test]
fn different_members_of_one_map_and_the_same_member_of_two_maps_are_fine() {
    assert!(ClipList::load(&two(&[("member", "\"Other.bvh\"")])).is_ok());
    assert!(ClipList::load(&two(&[("map", "\"clips/other.map.ron\"")])).is_ok());
}

#[test]
fn members_of_two_folders_are_two_files_unless_their_joined_names_are_equal() {
    let with = |first: &str, second: &str| {
        let entries = [
            entry(&[("member", first)]),
            entry_named("other", &[("member", second)]),
        ];
        ClipList::load(&list_of(1, "bodies/human.body.ron", &entries))
    };
    assert!(with("\"a/w.bvh\"", "\"b/w.bvh\"").is_ok());
    match with("\"a/w.bvh\"", "\"a_w.bvh\"") {
        Err(ListError::Clash { reason, .. }) => assert!(reason.contains("member"), "{reason}"),
        other => panic!("expected a clash, got {other:?}"),
    }
}

#[test]
fn licences_are_not_judged_when_the_list_loads() {
    let text = one(&[("licence", "\"CC-BY-NC-4.0\"")]);
    assert!(ClipList::load(&text).is_ok());
}

#[test]
fn white_space_at_the_start_or_end_of_a_text_is_refused() {
    for key in ["title", "author", "url", "licence"] {
        for value in ["\" x\"", "\"x \""] {
            let (clip, found, _, _) = key_error(&one(&[(key, value)]));
            assert_eq!((clip.as_deref(), found), (Some("walk"), key), "{value}");
        }
    }
}

#[test]
fn a_map_whose_stem_is_the_licence_file_is_refused_in_any_case() {
    for map in ["clips/LICENSES.md.map.ron", "clips/licenses.MD.map.ron"] {
        let (_, key, _, _) = key_error(&one(&[("map", &format!("\"{map}\""))]));
        assert_eq!(key, "map", "{map}");
    }
}
