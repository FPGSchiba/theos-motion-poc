//! Nothing but the command line depends on the viewer.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;

use cargo_metadata::MetadataCommand;

/// The crates that may depend on the viewer.
const ALLOWED: [&str; 2] = ["motion-viewer", "motion-cli"];
/// The crates no one else may reach.
const FORBIDDEN: [&str; 2] = ["rerun", "motion-viewer"];

/// Package name to the names it depends on, of every kind.
type Graph = BTreeMap<String, BTreeSet<String>>;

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

// AC: MP-04.1
#[test]
fn nothing_but_the_command_line_depends_on_the_viewer() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let metadata = MetadataCommand::new()
        .current_dir(&root)
        .other_options(vec!["--locked".to_owned(), "--offline".to_owned()])
        .exec()
        .expect("cargo metadata works on the locked workspace");
    let resolve = metadata
        .resolve
        .as_ref()
        .expect("the metadata has a resolve");
    let name_of = |id: &cargo_metadata::PackageId| {
        metadata
            .packages
            .iter()
            .find(|package| &package.id == id)
            .map(|package| package.name.to_string())
    };
    let mut graph = Graph::new();
    for node in &resolve.nodes {
        let Some(name) = name_of(&node.id) else {
            continue;
        };
        let deps = node
            .deps
            .iter()
            .filter_map(|dep| name_of(&dep.pkg))
            .collect();
        graph
            .entry(name)
            .or_default()
            .extend::<BTreeSet<String>>(deps);
    }
    let mut checked = 0;
    for id in &metadata.workspace_members {
        let name = name_of(id).expect("a member is a package");
        if ALLOWED.contains(&name.as_str()) {
            continue;
        }
        checked += 1;
        let path = forbidden_path(&graph, &name);
        assert!(path.is_none(), "{name} reaches the viewer: {path:?}");
    }
    assert!(checked >= 2, "the walk looked at the workspace crates");
}
