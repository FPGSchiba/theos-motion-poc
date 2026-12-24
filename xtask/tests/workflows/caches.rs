//! What CI caches: every run restores, only a run of `main` saves.

use std::collections::BTreeSet;

use cargo_metadata::MetadataCommand;
use xtask::verdict::GATE_ORDER;
use yaml_rust2::Yaml;

use crate::support::{
    CI, PLATFORMS, SETUP_ACTION, TestResult, USES_SETUP, WORKFLOWS, XTASK_ACTION, action_of,
    action_steps, all_jobs, entries, every_step, parse, read, root,
};

/// True for a push to `main`, a manual run on `main` and the weekly run, which has the ref of the
/// default branch. A pull request has the ref `refs/pull/<n>/merge`.
const ON_MAIN: &str = "github.ref == 'refs/heads/main'";

const RUST_CACHE: &str = "Swatinem/rust-cache";
const CACHE_SAVE: &str = "actions/cache/save";
const CACHE_RESTORE: &str = "actions/cache/restore";

/// The runner image in the key of the cached xtask, and the step that reads it.
const IMAGE: &str = "steps.image.outputs.os";
const READS_IMAGE: &str = r#"echo "os=${ImageOS}" >> "$GITHUB_OUTPUT""#;

/// The step of a local action with the id `id`.
fn step_with_id(file: &str, id: &str) -> TestResult<Yaml> {
    action_steps(file)?
        .into_iter()
        .find(|step| step["id"].as_str() == Some(id))
        .ok_or_else(|| format!("{file} has no step {id}").into())
}

/// The one step of a local action that uses `action`.
fn step_of(file: &str, action: &str) -> TestResult<Yaml> {
    let steps: Vec<Yaml> = action_steps(file)?
        .into_iter()
        .filter(|step| action_of(step) == Some(action))
        .collect();
    match &steps[..] {
        [step] => Ok(step.clone()),
        _ => Err(format!("{file} uses {action} {} times", steps.len()).into()),
    }
}

// AC: MP-00.1
#[test]
fn only_a_run_of_main_saves_a_cache() -> TestResult {
    for (place, step) in every_step()? {
        let Some(action) = action_of(&step) else {
            continue;
        };
        match action {
            RUST_CACHE => assert_eq!(
                step["with"]["save-if"].as_str(),
                Some(format!("${{{{ inputs.save-cache == 'true' && {ON_MAIN} }}}}").as_str()),
                "{place}"
            ),
            CACHE_SAVE => assert_eq!(
                step["if"].as_str(),
                Some(format!("inputs.save-xtask == 'true' && {ON_MAIN}").as_str()),
                "{place}"
            ),
            // By default this one saves a cache at the end of every job.
            "astral-sh/setup-uv" => assert_eq!(
                step["with"]["enable-cache"].as_bool(),
                Some(false),
                "{place}"
            ),
            // Any other action must be known not to save: `actions/cache` itself would.
            _ => assert!(
                [
                    "actions/checkout",
                    CACHE_RESTORE,
                    "taiki-e/install-action",
                    "./.github/actions/setup",
                    "./.github/actions/xtask",
                ]
                .contains(&action),
                "{place}: {action}"
            ),
        }
    }
    Ok(())
}

// AC: MP-00.1
#[test]
fn each_build_has_its_own_cache() -> TestResult {
    let mut keys = Vec::new();
    for job in all_jobs()? {
        for step in job.steps_using(USES_SETUP)? {
            let with = &step["with"];
            let key = with["cache-key"].as_str().ok_or("no cache key")?;
            assert!(with["save-cache"].is_badvalue(), "{}", job.id);
            assert_eq!(key, job.id);
            // The jobs that only run xtask are on Linux and restore what `gate` built.
            let saves_xtask = with["save-xtask"].as_bool();
            assert_eq!(saves_xtask, (job.id == "gate").then_some(true), "{key}");
            keys.push((job.file, job.id.clone()));
        }
    }
    let expected = [
        (CI, "gate"),
        (CI, "test"),
        (CI, "python"),
        (PLATFORMS, "windows"),
        (PLATFORMS, "macos"),
    ]
    .map(|(file, id)| (file, id.to_owned()));
    assert_eq!(keys, expected);
    Ok(())
}

// AC: MP-00.4
#[test]
fn the_cached_xtask_is_the_one_of_the_same_source() -> TestResult {
    let saved = step_of(SETUP_ACTION, CACHE_SAVE)?;
    let restored = step_of(XTASK_ACTION, CACHE_RESTORE)?;
    // No `restore-keys`: they would accept a binary of other source.
    assert_eq!(entries(&saved["with"])?, entries(&restored["with"])?);
    let with = entries(&saved["with"])?;
    let names: Vec<&str> = with.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["path", "key"]);
    let key = &with[1].1;
    for source in [
        "runner.os",
        "runner.arch",
        IMAGE,
        "xtask/**",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        ".cargo/**",
    ] {
        assert!(key.contains(source), "{source} is not in {key}");
    }

    // Both read the image the same way: a binary of a newer image may not start on an older one.
    for file in [SETUP_ACTION, XTASK_ACTION] {
        let image = step_with_id(file, "image")?;
        assert_eq!(image["run"].as_str(), Some(READS_IMAGE), "{file}");
    }

    // On a miss the binary is built, by the action and into the folder `cargo xtask` uses.
    let build = step_of(XTASK_ACTION, USES_SETUP)?;
    assert_eq!(
        build["if"].as_str(),
        Some("steps.restore.outputs.cache-hit != 'true'")
    );
    assert_eq!(build["with"]["save-cache"].as_str(), Some("false"));
    assert_eq!(build["with"]["cache-key"].as_str(), Some("gate"));
    let folder = "--target-dir target/xtask-bin";
    assert!(read(".cargo/config.toml")?.contains(folder));
    let builds = action_steps(SETUP_ACTION)?.iter().any(|step| {
        step["run"].as_str() == Some(&format!("cargo build --locked --package xtask {folder}"))
            && step["if"].is_badvalue()
    });
    assert!(builds, "the setup action always builds xtask");
    Ok(())
}

/// The folders, from the root, of the crates of the workspace that xtask is built from, directly or
/// through one another, without its own.
fn local_crates_of_xtask() -> TestResult<BTreeSet<String>> {
    let metadata = MetadataCommand::new()
        .manifest_path(root()?.join("Cargo.toml"))
        .no_deps()
        .exec()?;
    let mut found = BTreeSet::new();
    let mut pending = vec!["xtask".to_owned()];
    while let Some(name) = pending.pop() {
        let package = metadata
            .packages
            .iter()
            .find(|package| package.name.as_str() == name)
            .ok_or_else(|| format!("{name} is not a package of the workspace"))?;
        for dependency in &package.dependencies {
            let Some(path) = &dependency.path else {
                continue;
            };
            let folder = path.strip_prefix(&metadata.workspace_root)?;
            let folder: Vec<&str> = folder.components().map(|part| part.as_str()).collect();
            if found.insert(folder.join("/")) {
                pending.push(dependency.name.clone());
            }
        }
    }
    Ok(found)
}

// AC: MP-00.4, MP-01.7
#[test]
fn the_key_of_the_cached_xtask_names_every_local_crate_it_is_built_from() -> TestResult {
    let crates = local_crates_of_xtask()?;
    assert!(crates.contains("crates/motion-formats"), "{crates:?}");
    for (file, action) in [(SETUP_ACTION, CACHE_SAVE), (XTASK_ACTION, CACHE_RESTORE)] {
        let step = step_of(file, action)?;
        let key = step["with"]["key"].as_str().ok_or("no key")?;
        for folder in &crates {
            let glob = format!("'{folder}/**'");
            assert!(key.contains(&glob), "{file}: {glob} is not in {key}");
        }
    }
    Ok(())
}

// AC: MP-00.1
#[test]
fn workflows_that_share_a_cache_build_with_the_same_settings() -> TestResult {
    // The build cache is keyed on the `CARGO_…` variables, and any job can build xtask.
    let environments: BTreeSet<Vec<(String, String)>> = WORKFLOWS
        .iter()
        .map(|file| entries(&parse(file)?["env"]))
        .collect::<TestResult<_>>()?;
    assert_eq!(environments.len(), 1, "{environments:?}");
    Ok(())
}

// AC: MP-00.3
#[test]
fn the_setup_action_installs_uv_for_python_alone() -> TestResult {
    // The action looks for the word in the list of checks.
    let with_the_word: Vec<&str> = GATE_ORDER
        .iter()
        .map(|check| check.name())
        .filter(|name| name.contains("python"))
        .collect();
    assert_eq!(with_the_word, ["python"]);
    let uv = step_of(SETUP_ACTION, "astral-sh/setup-uv")?;
    assert_eq!(uv["if"].as_str(), Some("contains(inputs.checks, 'python')"));
    assert_eq!(
        uv["with"]["version"].as_str(),
        Some("${{ steps.uv.outputs.version }}")
    );
    Ok(())
}

// AC: MP-00.3
#[test]
fn the_setup_action_installs_the_pinned_tools_of_the_checks_it_is_given() -> TestResult {
    let tools = step_with_id(SETUP_ACTION, "tools")?;
    assert_eq!(
        entries(&tools["env"])?,
        [("CHECKS".to_owned(), "${{ inputs.checks }}".to_owned())]
    );
    let command = tools["run"].as_str().ok_or("no command")?;
    let reads = r#"spec="$(cargo xtask tools --print-install-spec --for "$CHECKS")""#;
    assert!(command.contains(reads), "{command}");
    assert!(command.contains(r#"echo "spec=${spec}" >> "$GITHUB_OUTPUT""#));
    let install = step_of(SETUP_ACTION, "taiki-e/install-action")?;
    assert_eq!(
        entries(&install["with"])?,
        [(
            "tool".to_owned(),
            "${{ steps.tools.outputs.spec }}".to_owned()
        )]
    );

    let uv = step_with_id(SETUP_ACTION, "uv")?;
    let command = uv["run"].as_str().ok_or("no command")?;
    assert!(command.contains(r#"version="$(cargo xtask tools --print-pin uv)""#));
    assert!(command.contains(r#"echo "version=${version}" >> "$GITHUB_OUTPUT""#));
    Ok(())
}
