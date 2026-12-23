//! Shape of the workspace: its members, their documentation and their shared version.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use cargo_metadata::{MetadataCommand, Package};

type TestResult = Result<(), Box<dyn Error>>;

/// The workspace root and its member packages, as `cargo metadata --no-deps` reports them.
fn load_workspace() -> Result<(PathBuf, Vec<Package>), Box<dyn Error>> {
    let metadata = MetadataCommand::new().no_deps().exec()?;
    let root = metadata.workspace_root.clone().into_std_path_buf();
    let members = metadata.workspace_packages().into_iter().cloned().collect();
    Ok((root, members))
}

/// The directory of a package manifest, relative to the workspace root and joined with `/`.
fn relative_dir(root: &Path, package: &Package) -> Result<String, Box<dyn Error>> {
    let manifest = package.manifest_path.as_std_path();
    let dir = manifest.parent().ok_or("manifest path has no parent")?;
    let relative = dir.strip_prefix(root)?;
    let parts: Vec<&str> = relative
        .components()
        .map(|part| part.as_os_str().to_str().ok_or("non-UTF-8 path component"))
        .collect::<Result<_, _>>()?;
    Ok(parts.join("/"))
}

fn read_manifest(path: &Path) -> Result<toml::Table, Box<dyn Error>> {
    Ok(fs::read_to_string(path)?.parse::<toml::Table>()?)
}

// AC: MP-00.1
#[test]
fn the_workspace_has_no_other_member_than_expected() -> TestResult {
    let (root, packages) = load_workspace()?;
    let mut actual = Vec::new();
    for package in &packages {
        actual.push(format!(
            "{}@{}",
            package.name,
            relative_dir(&root, package)?
        ));
    }
    actual.sort();
    let expected = ["xtask@xtask"];
    assert_eq!(actual, expected);
    Ok(())
}

// AC: MP-00.1
#[test]
fn every_member_has_readme_and_crate_docs() -> TestResult {
    let (root, packages) = load_workspace()?;
    for package in &packages {
        let dir = root.join(relative_dir(&root, package)?);
        assert!(
            dir.join("README.md").is_file(),
            "{} has no README.md",
            package.name
        );
        let sources: Vec<PathBuf> = ["src/lib.rs", "src/main.rs"]
            .iter()
            .map(|source| dir.join(source))
            .filter(|path| path.is_file())
            .collect();
        assert!(
            !sources.is_empty(),
            "{} has neither src/lib.rs nor src/main.rs",
            package.name
        );
        for source in sources {
            let text = fs::read_to_string(&source)?;
            assert!(
                text.starts_with("//!"),
                "{} does not start with crate docs (`//!`)",
                source.display()
            );
        }
    }
    Ok(())
}

// AC: MP-00.1
#[test]
fn every_member_inherits_the_package_settings_and_lints_of_the_workspace() -> TestResult {
    let (root, packages) = load_workspace()?;
    let root_manifest = read_manifest(&root.join("Cargo.toml"))?;
    let shared = root_manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .ok_or("the root manifest has no `[workspace.package]`")?;
    let shared_text = |key: &str| shared.get(key).and_then(toml::Value::as_str);
    let version = shared_text("version").ok_or("`[workspace.package]` has no `version`")?;
    assert_eq!(shared_text("edition"), Some("2024"));
    assert_eq!(
        shared.get("publish"),
        Some(&toml::Value::Boolean(false)),
        "no crate of this repo is published"
    );
    let inherited = toml::Value::Table(toml::Table::from_iter([(
        "workspace".to_owned(),
        toml::Value::Boolean(true),
    )]));
    for package in &packages {
        assert_eq!(package.version.to_string(), version, "{}", package.name);
        let manifest = read_manifest(package.manifest_path.as_std_path())?;
        let declared = manifest.get("package").ok_or("no `[package]`")?;
        for key in ["version", "edition", "publish"] {
            assert_eq!(
                declared.get(key),
                Some(&inherited),
                "{} must declare `{key}.workspace = true`",
                package.name
            );
        }
        assert_eq!(
            manifest.get("lints"),
            Some(&inherited),
            "{} must have `[lints]` with `workspace = true`",
            package.name
        );
    }
    Ok(())
}

// AC: MP-00.7
#[test]
fn ruff_leaves_out_the_files_that_do_not_run_the_python_check() -> TestResult {
    let (root, _) = load_workspace()?;
    let project = read_manifest(&root.join("pyproject.toml"))?;
    let ruff = &project["tool"]["ruff"];
    for (list, pattern) in [
        (&ruff["extend-exclude"], "*.ipynb"),
        (&ruff["format"]["exclude"], "*.md"),
    ] {
        let list = list.as_array().ok_or("not a list")?;
        assert!(
            list.iter().any(|item| item.as_str() == Some(pattern)),
            "{pattern}"
        );
    }
    Ok(())
}
