//! Nothing but the command line depends on the viewer.
//!
//! The dependencies come from `Cargo.lock`: it names those of every platform, of every kind, and
//! needs neither cargo nor a downloaded crate.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use toml::{Table, Value};

/// The crates that may depend on the viewer.
const ALLOWED: [&str; 2] = ["motion-viewer", "motion-cli"];
/// The crates no one else may reach.
const FORBIDDEN: [&str; 2] = ["rerun", "motion-viewer"];

/// Package name to the names it depends on, of every kind.
type Graph = BTreeMap<String, BTreeSet<String>>;

/// What a `Cargo.lock` says about the packages.
#[derive(Debug)]
struct Lock {
    /// Versions of one package count as one, so no path is missed.
    graph: Graph,
    /// The packages of the workspace: those without a source.
    members: Vec<String>,
}

impl Lock {
    fn parse(text: &str) -> Result<Self, String> {
        let table: Table = text.parse().map_err(|e| format!("not TOML: {e}"))?;
        let packages = table
            .get("package")
            .and_then(Value::as_array)
            .ok_or("no list of packages")?;
        let mut graph = Graph::new();
        let mut members = Vec::new();
        for package in packages {
            let name = text_of(package, "name")?;
            if package.get("source").is_none() {
                members.push(name.to_owned());
            }
            let dependencies = graph.entry(name.to_owned()).or_default();
            let entries = package.get("dependencies").and_then(Value::as_array);
            for entry in entries.into_iter().flatten() {
                let entry = entry.as_str().ok_or("a dependency that is no text")?;
                dependencies.insert(resolve(packages, entry)?.to_owned());
            }
        }
        Ok(Self { graph, members })
    }
}

fn text_of<'a>(package: &'a Value, key: &str) -> Result<&'a str, String> {
    package
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("a package without {key}: {package}"))
}

/// The name of the one package that `entry` means: `name`, `name version` or
/// `name version (source)`, as short as it is unambiguous.
fn resolve<'a>(packages: &'a [Value], entry: &str) -> Result<&'a str, String> {
    let mut words = entry.splitn(3, ' ');
    let wanted = [
        ("name", words.next()),
        ("version", words.next()),
        (
            "source",
            words.next().map(|s| s.trim_matches(['(', ')'].as_slice())),
        ),
    ];
    let mut found = packages.iter().filter(|package| {
        wanted.iter().all(|(key, value)| {
            value.is_none_or(|value| package.get(key).and_then(Value::as_str) == Some(value))
        })
    });
    match (found.next(), found.next()) {
        (Some(package), None) => text_of(package, "name"),
        (None, _) => Err(format!("`{entry}` names no package")),
        (Some(_), Some(_)) => Err(format!("`{entry}` names several packages")),
    }
}

/// The shortest path from `start` to a forbidden crate, if there is one.
fn forbidden_path(graph: &Graph, start: &str) -> Option<Vec<String>> {
    let mut before: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue = VecDeque::from([start]);
    while let Some(name) = queue.pop_front() {
        for next in graph.get(name).into_iter().flatten() {
            let next = next.as_str();
            if next == start || before.contains_key(next) {
                continue;
            }
            before.insert(next, name);
            if FORBIDDEN.contains(&next) {
                let mut path = vec![next.to_owned()];
                let mut at = next;
                while let Some(&from) = before.get(at) {
                    path.push(from.to_owned());
                    at = from;
                }
                path.push(start.to_owned());
                path.reverse();
                path.dedup();
                return Some(path);
            }
            queue.push_back(next);
        }
    }
    None
}

fn graph_of(edges: &[(&str, &[&str])]) -> Graph {
    edges
        .iter()
        .map(|(from, to)| {
            (
                (*from).to_owned(),
                to.iter().map(|t| (*t).to_owned()).collect(),
            )
        })
        .collect()
}

// AC: MP-04.1
#[test]
fn the_walk_finds_a_forbidden_path_in_a_made_up_graph() {
    let graph = graph_of(&[
        ("sim", &["record", "serde"]),
        ("record", &["helper"]),
        ("helper", &["rerun"]),
        ("clean", &["serde"]),
    ]);
    let path = forbidden_path(&graph, "sim").expect("sim reaches rerun");
    assert_eq!(path, ["sim", "record", "helper", "rerun"]);
    assert_eq!(forbidden_path(&graph, "clean"), None);
}

/// A made-up lock file with two versions of `twin`, the second from two sources, and `last`, which
/// depends on `entry`.
fn made_up_lock(entry: &str) -> String {
    let package = |name: &str, version: &str, source: &str| {
        format!("[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n{source}\n")
    };
    [
        package("alone", "1.0.0", "source = \"registry+one\""),
        package("twin", "1.0.0", "source = \"registry+one\""),
        package("twin", "2.0.0", "source = \"registry+one\""),
        package("twin", "2.0.0", "source = \"git+two\""),
        package("last", "0.1.0", &format!("dependencies = [\"{entry}\"]")),
    ]
    .concat()
}

// AC: MP-04.1
#[test]
fn every_form_of_a_dependency_in_a_lock_file_is_resolved() {
    for (entry, name) in [
        ("alone", "alone"),
        ("alone 1.0.0", "alone"),
        ("twin 1.0.0", "twin"),
        ("twin 2.0.0 (registry+one)", "twin"),
        ("twin 2.0.0 (git+two)", "twin"),
    ] {
        let lock = Lock::parse(&made_up_lock(entry)).expect(entry);
        assert_eq!(lock.graph["last"], BTreeSet::from([name.to_owned()]));
        assert_eq!(lock.members, ["last"]);
    }
}

// AC: MP-04.1
#[test]
fn a_dependency_that_names_no_single_package_is_an_error() {
    for entry in [
        "missing",
        "alone 2.0.0",
        "twin 2.0.0 (git+one)",
        "twin",
        "twin 2.0.0",
    ] {
        let error = Lock::parse(&made_up_lock(entry)).expect_err(entry);
        assert!(error.contains(&format!("`{entry}`")), "{error}");
    }
}

// AC: MP-04.1
#[test]
fn nothing_but_the_command_line_depends_on_the_viewer() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    let text = std::fs::read_to_string(path).expect("Cargo.lock is committed");
    let lock = Lock::parse(&text).expect("a lock file of cargo");
    // Without these the walk below would pass on nothing.
    for name in FORBIDDEN {
        assert!(lock.graph.contains_key(name), "{name} is not locked");
    }
    for name in ALLOWED.into_iter().chain(["motion-record"]) {
        assert!(lock.members.iter().any(|m| m == name), "{name} is missing");
    }
    for name in &lock.members {
        if ALLOWED.contains(&name.as_str()) {
            continue;
        }
        let path = forbidden_path(&lock.graph, name);
        assert!(path.is_none(), "{name} reaches the viewer: {path:?}");
    }
}
