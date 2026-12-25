//! A small repository on the disk for the tests of a run: a body, a joint map, a clip list, the
//! licence table, and a BVH text of the stand-in body. Every motion here is made up.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use motion_formats::body::{self, Body};
use motion_formats::clip::{self, Clip};
use tempfile::TempDir;
use time::{Date, Month};
use xtask::checks::data_licences;

use crate::download::Downloader;
use crate::fetch::run::run;
use crate::fetch::{ClipFailure, FetchError, FetchPaths, Fetched, Summary};
use crate::store::sha256_hex;
use crate::table::{LicenceTable, Row};

/// The stand-in body of the clip tests.
pub(super) const BODY: &str =
    include_str!("../../../../motion-clips/tests/fixtures/standin.body.ron");
/// The table as it is committed, without a row.
pub(super) const EMPTY_TABLE: &str = "# Motion data licences\n\n\
| File | Source | URL | Licence | Fetched | SHA-256 |\n|---|---|---|---|---|---|\n";
/// The most bytes a download of these tests may have.
pub(super) const LIMIT: u64 = 1_000_000;

/// A day of December 2026.
pub(super) fn day(day: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, day).expect("a date")
}

/// One entry of the list; tests change its fields.
#[derive(Clone)]
pub(super) struct Entry {
    pub(super) name: &'static str,
    pub(super) title: &'static str,
    pub(super) url: String,
    pub(super) licence: &'static str,
    pub(super) sha256: String,
    pub(super) member: Option<&'static str>,
    pub(super) map: &'static str,
}

impl Entry {
    /// The clip `name` from `member` of `download`, which is at `url`.
    pub(super) fn new(
        name: &'static str,
        member: Option<&'static str>,
        url: String,
        download: &[u8],
    ) -> Self {
        Self {
            name,
            title: "Synthetic",
            url,
            licence: "cc-by-4.0",
            sha256: sha256_hex(download),
            member,
            map: "clips/made-up.map.ron",
        }
    }

    fn ron(&self) -> String {
        let member = self
            .member
            .map_or_else(String::new, |member| format!("member: {member:?}, "));
        format!(
            "(name: {:?}, title: {:?}, author: \"Nobody\", url: {:?}, licence: {:?}, \
             sha256: {:?}, {member}unit: 1.0, map: {:?}, play: Once(heading: 0.0)),\n",
            self.name, self.title, self.url, self.licence, self.sha256, self.map
        )
    }
}

/// A git repository with the ignore rules of this one.
pub(super) struct World {
    dir: TempDir,
    pub(super) paths: FetchPaths,
    pub(super) downloader: Downloader,
}

impl World {
    pub(super) fn new(entries: &[Entry]) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = dir.path();
        let init = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["init", "--quiet"])
            .output()
            .expect("git runs");
        assert!(init.status.success(), "{init:?}");
        for folder in ["bodies", "clips", "data"] {
            fs::create_dir(root.join(folder)).expect("a folder");
        }
        let world = Self {
            paths: FetchPaths {
                root: root.to_path_buf(),
                list: root.join("clips/clips.ron"),
                data: root.join("data"),
            },
            downloader: Downloader::for_tests(LIMIT),
            dir,
        };
        world.write(".gitignore", "/data/*\n!/data/LICENSES.md\n");
        world.write("bodies/human.body.ron", BODY);
        world.write("clips/made-up.map.ron", &map_text(&standin()));
        world.write("data/LICENSES.md", EMPTY_TABLE);
        world.list(entries);
        world
    }

    pub(super) fn root(&self) -> &Path {
        self.dir.path()
    }

    pub(super) fn write(&self, path: &str, text: &str) {
        fs::write(self.root().join(path), text).expect("writes");
    }

    pub(super) fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).expect("reads")
    }

    /// Writes the clip list.
    pub(super) fn list(&self, entries: &[Entry]) {
        let clips: String = entries.iter().map(Entry::ron).collect();
        self.write(
            "clips/clips.ron",
            &format!("(version: 1, body: \"bodies/human.body.ron\", clips: [\n{clips}])\n"),
        );
    }

    /// One run on a day of December 2026.
    pub(super) fn try_run(&self, on: u8) -> Result<Summary, FetchError> {
        run(&self.paths, &self.downloader, day(on))
    }

    pub(super) fn run(&self, on: u8) -> Vec<Result<Fetched, ClipFailure>> {
        let summary = self.try_run(on).expect("starts");
        let failed = summary.clips.iter().any(|clip| clip.result.is_err());
        assert_eq!(summary.failed(), failed);
        summary.clips.into_iter().map(|clip| clip.result).collect()
    }

    /// One run in which every clip is made: whether each was downloaded and written.
    pub(super) fn run_well(&self, on: u8) -> Vec<(bool, bool)> {
        self.run(on)
            .into_iter()
            .map(|result| result.expect("is made"))
            .map(|fetched| (fetched.downloaded, fetched.written))
            .collect()
    }

    /// Every file below `data/`, by its path with `/`.
    pub(super) fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut open = vec![(self.paths.data.clone(), String::new())];
        while let Some((folder, prefix)) = open.pop() {
            for entry in fs::read_dir(folder).expect("a folder") {
                let entry = entry.expect("an entry");
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                if entry.path().is_dir() {
                    open.push((entry.path(), format!("{name}/")));
                } else {
                    files.insert(name, fs::read(entry.path()).expect("reads"));
                }
            }
        }
        files
    }

    /// The names of the files below `data/`.
    pub(super) fn names(&self) -> Vec<String> {
        self.files().into_keys().collect()
    }

    pub(super) fn row(&self, file: &str) -> Option<Row> {
        LicenceTable::parse(&self.read("data/LICENSES.md"))
            .expect("has a table")
            .row(file)
    }

    /// The date of the row of `file`.
    pub(super) fn date(&self, file: &str) -> String {
        self.row(file).expect("a row").fetched
    }

    pub(super) fn clip(&self, name: &str) -> Clip {
        clip::load(&self.read(&format!("data/clips/{name}.clip.json"))).expect("a valid clip")
    }

    /// The gate's own check of `data/` passes.
    pub(super) fn assert_licences_pass(&self) {
        let verdict = data_licences::run(self.root()).expect("runs");
        assert!(verdict.passed(), "{:?}", verdict.findings);
        assert!(verdict.notes.is_empty(), "{:?}", verdict.notes);
    }
}

pub(super) fn standin() -> Body {
    body::load(BODY).expect("the stand-in body loads")
}

/// A joint map in which every part has a bone of its own name with the same axes.
fn map_text(body: &Body) -> String {
    let parts: Vec<String> = body
        .parts
        .iter()
        .map(|part| {
            format!(
                "(part: {0:?}, bone: {0:?}, x: (1.0, 0.0, 0.0), y: (0.0, 1.0, 0.0)),\n",
                part.name
            )
        })
        .collect();
    format!(
        "(version: 1, ankle_height: 0.08, parts: [\n{}])\n",
        parts.concat()
    )
}

/// A synthetic BVH of the stand-in body: it stands still, and the right arm swings `degrees`
/// further about Y with every one of 5 frames.
pub(super) fn bvh_text(degrees: u32) -> String {
    let body = standin();
    let pelvis = &body.parts[body.pelvis().expect("a pelvis")].name;
    let mut text = String::from("HIERARCHY\n");
    let mut order = Vec::new();
    bone(&mut text, &mut order, &body, pelvis, [0.0; 3]);
    text.push_str("MOTION\nFrames: 5\nFrame Time: 0.0333333\n");
    for frame in 0..5 {
        text.push_str("0 0.97 0 0 0 0");
        for part in &order[1..] {
            let angle = if part == "right_upper_arm" {
                degrees * frame
            } else {
                0
            };
            write!(text, " 0 0 {angle}").expect("writes to a string");
        }
        text.push('\n');
    }
    text
}

fn bone(text: &mut String, order: &mut Vec<String>, body: &Body, part: &str, parent: [f32; 3]) {
    let joint = body.parent_joint(part);
    let origin = joint.map_or([0.0, 0.97, 0.0], |joint| joint.anchor);
    let (keyword, channels) = if joint.is_none() {
        ("ROOT", "6 Xposition Yposition Zposition")
    } else {
        ("JOINT", "3")
    };
    let [x, y, z] = [0, 1, 2].map(|i| origin[i] - parent[i]);
    writeln!(
        text,
        "{keyword} {part}\n{{\nOFFSET {x:.5} {y:.5} {z:.5}\nCHANNELS {channels} Zrotation Xrotation Yrotation"
    )
    .expect("writes to a string");
    order.push(part.to_owned());
    let children = body.joints.iter().filter(|joint| joint.parent == part);
    let before = order.len();
    for joint in children {
        bone(text, order, body, &joint.child, origin);
    }
    if order.len() == before {
        text.push_str("End Site\n{\nOFFSET 0 0.05 0\n}\n");
    }
    text.push_str("}\n");
}
