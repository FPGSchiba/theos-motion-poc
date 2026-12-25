//! Tests of whole runs, in a repository on the disk and with a server on this machine.

use std::fs;

use super::*;
use crate::download::server::{Reply, Server};
use crate::download::{DownloadError, tests::zip_of};
use crate::licence::LicenceError;
use crate::list::ListError;
use crate::store::sha256_hex;
use crate::table::TableError;
use world::{BODY, EMPTY_TABLE, Entry, World, bvh_text};

mod world;

const PUNCH: &str = "made-up/set_punch.bvh";
const JAB: &str = "made-up/set_jab.bvh";
const PUNCH_CLIP: &str = "clips/punch.clip.json";
const JAB_CLIP: &str = "clips/jab.clip.json";

/// A zip of two synthetic BVH files, and one that is no BVH.
fn zip() -> Vec<u8> {
    zip_of(&[
        ("set/punch.bvh", bvh_text(20).as_bytes()),
        ("set/jab.bvh", bvh_text(10).as_bytes()),
        ("set/broken.bvh", b"HIERARCHY\nnonsense\n"),
    ])
}

/// A server with the zip, and the clips `punch` and `jab` of it.
fn two_clips() -> (Server, [Entry; 2]) {
    let zip = zip();
    let server = Server::start(&[
        ("/set.zip", Reply::ok(&zip)),
        ("/broken", Reply::status("500 Internal Server Error")),
    ]);
    let entry = |name, member| Entry::new(name, Some(member), server.url("/set.zip"), &zip);
    let entries = [entry("punch", "set/punch.bvh"), entry("jab", "set/jab.bvh")];
    (server, entries)
}

// AC: MP-03.4
#[test]
fn the_first_run_writes_the_bvh_the_clip_and_their_rows() {
    let (server, [punch, _]) = two_clips();
    let world = World::new(std::slice::from_ref(&punch));
    let fetched = world.run(24).remove(0).expect("is made");
    assert!(fetched.downloaded && fetched.written);
    assert!(fetched.report.steps > 0);
    assert_eq!(fetched.dropped.len(), world::standin().joints.len());

    assert_eq!(world.names(), ["LICENSES.md", PUNCH_CLIP, PUNCH]);
    assert_eq!(world.read("data/made-up/set_punch.bvh"), bvh_text(20));
    let clip = world.clip("punch");
    assert_eq!(
        (clip.name.as_str(), clip.body.as_deref()),
        ("punch", Some("human"))
    );
    assert_eq!(clip.source.title, "Synthetic, Nobody");
    assert_eq!(clip.source.url, punch.url);
    assert_eq!(clip.source.licence, "CC-BY-4.0");
    assert_eq!(clip.source.file.as_deref(), Some(PUNCH));

    let files = world.files();
    for (file, source) in [
        (PUNCH, "Synthetic, Nobody"),
        (PUNCH_CLIP, "Synthetic, Nobody, retargeted"),
    ] {
        let row = world.row(file).expect("a row");
        assert_eq!(row.source, source);
        assert_eq!(row.url, punch.url);
        assert_eq!(row.licence, "CC-BY-4.0");
        assert_eq!(row.fetched, "2026-12-24");
        assert_eq!(row.sha256, sha256_hex(&files[file]));
    }
    world.assert_licences_pass();
    assert_eq!(server.requests(), 1);
}

// AC: MP-03.4
#[test]
fn a_second_run_makes_no_request_and_changes_no_byte() {
    let (server, entries) = two_clips();
    let world = World::new(&entries);
    assert_eq!(world.run_well(24), [(true, true), (true, true)]);
    assert_eq!(server.requests(), 1, "one download serves both clips");
    let before = world.files();
    assert_eq!(world.run_well(25), [(false, false), (false, false)]);
    assert_eq!(server.requests(), 1);
    assert_eq!(world.files(), before);
    world.assert_licences_pass();
}

// AC: MP-03.4
#[test]
fn a_changed_body_makes_the_clip_again_without_a_request() {
    let (server, entries) = two_clips();
    let world = World::new(&entries[..1]);
    world.run_well(24);
    world.write(
        "bodies/human.body.ron",
        &BODY.replacen("name: \"human\"", "name: \"other\"", 1),
    );
    assert_eq!(world.run_well(25), [(false, true)]);
    assert_eq!(server.requests(), 1);
    assert_eq!(world.clip("punch").body.as_deref(), Some("other"));
    assert_eq!(world.date(PUNCH), "2026-12-24");
    assert_eq!(world.date(PUNCH_CLIP), "2026-12-25");
    world.assert_licences_pass();
}

// AC: MP-03.4
#[test]
fn a_deleted_or_changed_bvh_is_fetched_again_and_the_rows_keep_their_dates() {
    let (server, entries) = two_clips();
    let world = World::new(&entries[..1]);
    world.run_well(24);
    let before = world.files();
    let bvh = world.paths.data.join("made-up").join("set_punch.bvh");
    fs::remove_file(&bvh).expect("removes");
    assert_eq!(world.run_well(25), [(true, true)]);
    assert_eq!((server.requests(), world.files()), (2, before.clone()));
    fs::write(&bvh, "something else").expect("writes");
    assert_eq!(world.run_well(26), [(true, true)]);
    assert_eq!((server.requests(), world.files()), (3, before));
}

// AC: MP-03.4
#[test]
fn another_address_with_the_same_member_name_replaces_the_bvh_and_its_row() {
    let (a, b) = (
        zip_of(&[("w.bvh", bvh_text(20).as_bytes())]),
        zip_of(&[("w.bvh", bvh_text(10).as_bytes())]),
    );
    let server = Server::start(&[("/a.zip", Reply::ok(&a)), ("/b.zip", Reply::ok(&b))]);
    let first = Entry::new("walk", Some("w.bvh"), server.url("/a.zip"), &a);
    let world = World::new(std::slice::from_ref(&first));
    world.run_well(24);
    let file = "made-up/w.bvh";
    assert_eq!(world.read(&format!("data/{file}")), bvh_text(20));
    let second = Entry::new("walk", Some("w.bvh"), server.url("/b.zip"), &b);
    world.list(std::slice::from_ref(&second));
    world.run_well(25);
    assert_eq!(server.requests(), 2);
    assert_eq!(world.read(&format!("data/{file}")), bvh_text(10));
    let row = world.row(file).expect("a row");
    assert_eq!(row.url, second.url);
    assert_eq!(row.sha256, sha256_hex(bvh_text(10).as_bytes()));
    world.assert_licences_pass();
}

// AC: MP-03.4
#[test]
fn a_new_title_changes_the_row_of_the_bvh_but_not_its_date() {
    let (server, [punch, _]) = two_clips();
    let world = World::new(std::slice::from_ref(&punch));
    world.run_well(24);
    world.list(&[Entry {
        title: "Better | title",
        ..punch
    }]);
    assert_eq!(world.run_well(25), [(false, true)]);
    let row = world.row(PUNCH).expect("a row");
    assert_eq!(row.source, "Better | title, Nobody");
    assert_eq!(row.fetched, "2026-12-24");
    // The title stands in the clip file too, so that file is new.
    assert_eq!(world.date(PUNCH_CLIP), "2026-12-25");
    assert_eq!(server.requests(), 1);
    world.assert_licences_pass();
}

// AC: MP-03.4
#[test]
fn a_clip_that_fails_changes_nothing_and_the_other_clip_is_made() {
    type Expected = fn(&ClipFailure) -> bool;
    let (server, [punch, jab]) = two_clips();
    let bad: [(&str, Entry, Expected); 6] = [
        (
            "wrong hash",
            Entry {
                sha256: "0".repeat(64),
                ..punch.clone()
            },
            |f| matches!(f, ClipFailure::Download(e) if matches!(**e, DownloadError::Hash { .. })),
        ),
        (
            "server error",
            Entry {
                url: server.url("/broken"),
                ..punch.clone()
            },
            |f| matches!(f, ClipFailure::Download(e) if matches!(**e, DownloadError::Request { .. })),
        ),
        (
            "missing member",
            Entry {
                member: Some("other/punch.bvh"),
                ..punch.clone()
            },
            |f| matches!(f, ClipFailure::Download(e) if matches!(**e, DownloadError::MissingMember { .. })),
        ),
        (
            "no BVH",
            Entry {
                member: Some("set/broken.bvh"),
                ..punch.clone()
            },
            |f| matches!(f, ClipFailure::Import { file, .. } if file == "made-up/set_broken.bvh"),
        ),
        (
            "no map",
            Entry {
                map: "clips/none.map.ron",
                ..punch.clone()
            },
            |f| matches!(f, ClipFailure::MapRead { map, .. } if map == "clips/none.map.ron"),
        ),
        (
            "refused licence",
            Entry {
                licence: "CC-BY-NC-4.0",
                ..punch.clone()
            },
            |f| matches!(f, ClipFailure::Licence(LicenceError::NonCommercial)),
        ),
    ];
    for (what, entry, expected) in bad {
        let world = World::new(std::slice::from_ref(&punch));
        world.run_well(24);
        // The BVH does not fit its row any more, so the clip needs the download again.
        world.write("data/made-up/set_punch.bvh", "damaged");
        let before = world.files();
        world.list(&[entry, jab.clone()]);
        let results = world.run(25);
        let failure = results[0].as_ref().expect_err(what);
        assert!(expected(failure), "{what}: {failure}");
        assert!(results[1].is_ok(), "{what}: {:?}", results[1]);
        let mut after = world.files();
        assert!(after.remove(JAB).is_some() && after.remove(JAB_CLIP).is_some());
        after.remove("LICENSES.md");
        for (file, bytes) in after {
            assert_eq!(before.get(&file), Some(&bytes), "{what}: {file}");
        }
        assert_eq!(world.date(PUNCH), "2026-12-24", "{what}");
        assert_eq!(world.date(PUNCH_CLIP), "2026-12-24", "{what}");
        assert_eq!(world.date(JAB), "2026-12-25", "{what}");
    }
}

// AC: MP-03.4
#[test]
fn a_refused_licence_makes_no_request() {
    let (server, [punch, _]) = two_clips();
    let world = World::new(&[Entry {
        licence: "CC-BY-ND-4.0",
        ..punch
    }]);
    let results = world.run(24);
    assert!(matches!(
        results[0],
        Err(ClipFailure::Licence(LicenceError::NoDerivatives))
    ));
    assert_eq!(server.requests(), 0);
    assert_eq!(world.names(), ["LICENSES.md"]);
    assert_eq!(world.read("data/LICENSES.md"), EMPTY_TABLE);
}

// AC: MP-03.4
#[test]
fn a_download_that_is_too_large_fails_its_clip() {
    let (server, entries) = two_clips();
    let mut world = World::new(&entries);
    world.downloader = Downloader::for_tests(100);
    for result in world.run(24) {
        let failure = result.expect_err("too large");
        assert!(
            matches!(&failure, ClipFailure::Download(e) if matches!(**e, DownloadError::TooLarge { .. })),
            "{failure}"
        );
    }
    assert_eq!(server.requests(), 1, "a failed download is not tried again");
    assert_eq!(world.names(), ["LICENSES.md"]);
}

// AC: MP-03.4
#[test]
fn a_bvh_without_a_zip_is_stored_under_the_name_of_the_clip_and_follows_the_hash_of_the_list() {
    let (one, two) = (bvh_text(20), bvh_text(10));
    let server = Server::start(&[("/one", Reply::ok(one.as_bytes()))]);
    let entry = Entry::new("punch", None, server.url("/one"), one.as_bytes());
    let world = World::new(std::slice::from_ref(&entry));
    assert_eq!(world.run_well(24), [(true, true)]);
    assert_eq!(world.read("data/made-up/punch.bvh"), one);
    world.assert_licences_pass();
    // The list means another file now: the stored one does not count, though its row fits.
    world.list(&[Entry {
        sha256: sha256_hex(two.as_bytes()),
        ..entry
    }]);
    assert!(world.run(25)[0].is_err());
    assert_eq!(server.requests(), 2);
}

// AC: MP-03.4
#[test]
fn a_corrected_folder_of_the_member_fetches_the_other_file() {
    let zip = zip_of(&[
        ("a/w.bvh", bvh_text(20).as_bytes()),
        ("b/w.bvh", bvh_text(10).as_bytes()),
    ]);
    let server = Server::start(&[("/w.zip", Reply::ok(&zip))]);
    let entry = Entry::new("w", Some("a/w.bvh"), server.url("/w.zip"), &zip);
    let world = World::new(std::slice::from_ref(&entry));
    world.run_well(24);
    let first = world.clip("w");
    world.list(&[Entry {
        member: Some("b/w.bvh"),
        ..entry
    }]);
    assert_eq!(world.run_well(25), [(true, true)]);
    assert_eq!(server.requests(), 2);
    let second = world.clip("w");
    assert_ne!(first.joints, second.joints);
    assert_eq!(second.source.file.as_deref(), Some("made-up/b_w.bvh"));
    assert_eq!(world.read("data/made-up/b_w.bvh"), bvh_text(10));
    world.assert_licences_pass();
}

// AC: MP-03.4
#[test]
fn every_clip_of_a_bvh_that_came_in_this_run_says_so() {
    let (server, [punch, _]) = two_clips();
    let again = Entry {
        name: "again",
        ..punch.clone()
    };
    let world = World::new(&[punch, again]);
    assert_eq!(world.run_well(24), [(true, true), (true, true)]);
    assert_eq!(server.requests(), 1);
    assert_eq!(world.run_well(25), [(false, false), (false, false)]);
}

// AC: MP-03.4
#[test]
fn a_run_that_was_killed_leaves_nothing_behind_after_the_next_one() {
    let (_server, entries) = two_clips();
    let world = World::new(&entries);
    world.run_well(24);
    let before = world.files();
    for file in ["LICENSES.md", PUNCH, JAB_CLIP] {
        world.write(&format!("data/{file}.part"), "half a fi");
    }
    assert_eq!(world.run_well(25), [(false, false), (false, false)]);
    assert_eq!(world.files(), before);
}

// AC: MP-03.4
#[test]
fn a_crash_between_the_files_and_the_table_heals() {
    let (server, entries) = two_clips();
    let world = World::new(&entries);
    world.run_well(24);
    let before = world.files();
    // As if the files were renamed and the table was not.
    world.write("data/LICENSES.md", EMPTY_TABLE);
    assert_eq!(world.run_well(24), [(true, false), (true, false)]);
    assert_eq!((server.requests(), world.files()), (2, before));
    world.assert_licences_pass();
}

// AC: MP-03.4
#[test]
fn the_shipped_settings_refuse_plain_http() {
    let (server, entries) = two_clips();
    let world = World::new(&entries);
    let summary = fetch_clips(&world.paths).expect("starts");
    assert!(summary.failed());
    assert_eq!(summary.clips[0].name, "punch");
    for clip in &summary.clips {
        assert!(
            matches!(&clip.result, Err(ClipFailure::Download(e)) if matches!(**e, DownloadError::NotHttps { .. })),
            "{:?}",
            clip.result
        );
    }
    assert_eq!(server.requests(), 0);
}

// AC: MP-03.4
#[cfg(unix)]
#[test]
fn data_may_be_a_link_to_a_folder() {
    let (server, entries) = two_clips();
    let world = World::new(&entries);
    let shared = world.root().join("shared");
    fs::rename(&world.paths.data, &shared).expect("moves");
    std::os::unix::fs::symlink(&shared, &world.paths.data).expect("links");
    world.run_well(24);
    assert_eq!(world.run_well(25), [(false, false), (false, false)]);
    assert_eq!(server.requests(), 1);
    assert!(shared.join("made-up/set_punch.bvh").exists());
    let kind = fs::symlink_metadata(&world.paths.data).expect("is there");
    assert!(kind.file_type().is_symlink());
    world.assert_licences_pass();
}

// AC: MP-03.4
#[test]
fn a_list_body_or_table_that_cannot_be_used_stops_the_run_before_any_request() {
    let (server, entries) = two_clips();
    let broken = |path: &str, text: Option<&str>| {
        let world = World::new(&entries);
        match text {
            Some(text) => world.write(path, text),
            None => fs::remove_file(world.root().join(path)).expect("removes"),
        }
        let error = world.try_run(24).expect_err("cannot start");
        let file = path.rsplit('/').next().expect("a name");
        assert!(error.to_string().contains(file), "{error}");
        error
    };
    for path in [
        "clips/clips.ron",
        "bodies/human.body.ron",
        "data/LICENSES.md",
    ] {
        let error = broken(path, None);
        assert!(matches!(error, FetchError::Read { .. }), "{error}");
    }
    let error = broken(
        "clips/clips.ron",
        Some("(version: 2, body: \"b\", clips: [])"),
    );
    assert!(
        matches!(
            &error,
            FetchError::List {
                source: ListError::Version { found: 2, .. },
                ..
            }
        ),
        "{error}"
    );
    let error = broken("bodies/human.body.ron", Some("()"));
    assert!(matches!(error, FetchError::Body { .. }), "{error}");
    let error = broken("data/LICENSES.md", Some("no table"));
    assert!(
        matches!(
            &error,
            FetchError::Table {
                source: TableError::NoTable,
                ..
            }
        ),
        "{error}"
    );
    assert_eq!(server.requests(), 0);
}
