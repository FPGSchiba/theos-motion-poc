//! Reading the workflow files: their jobs, their steps and what the steps run.

use std::error::Error;
use std::fs;
use std::path::PathBuf;

use xtask::gate::{Selection, parse_selectable};
use xtask::verdict::Check;
use yaml_rust2::{Yaml, YamlLoader};

pub type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// Every workflow. [`the_lists_name_every_file`] keeps this list and [`ACTIONS`] complete.
pub const WORKFLOWS: [&str; 5] = [
    ".github/workflows/approval.yml",
    ".github/workflows/ci.yml",
    ".github/workflows/platforms.yml",
    ".github/workflows/pr.yml",
    ".github/workflows/settings.yml",
];

pub const CI: &str = WORKFLOWS[1];
pub const PR: &str = WORKFLOWS[3];
pub const APPROVAL: &str = WORKFLOWS[0];
pub const PLATFORMS: &str = WORKFLOWS[2];
pub const SETTINGS: &str = WORKFLOWS[4];

/// Every local action, and the step that uses it.
pub const ACTIONS: [&str; 2] = [SETUP_ACTION, XTASK_ACTION];
pub const SETUP_ACTION: &str = ".github/actions/setup/action.yml";
pub const XTASK_ACTION: &str = ".github/actions/xtask/action.yml";
pub const USES_SETUP: &str = "./.github/actions/setup";
pub const USES_XTASK: &str = "./.github/actions/xtask";

/// How a job calls the cached xtask binary, which only exists under this name on Linux.
pub const CACHED_XTASK: &str = "target/xtask-bin/debug/xtask --root . ";

/// How a job calls xtask through cargo, on any system.
pub const CARGO_XTASK: &str = "cargo xtask ";

pub fn root() -> TestResult<PathBuf> {
    Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask has no parent folder")?
        .to_path_buf())
}

/// The text of a file of the repository, given by its path from the root with `/`.
pub fn read(relative: &str) -> TestResult<String> {
    fs::read_to_string(root()?.join(relative))
        .map_err(|error| format!("{relative}: {error}").into())
}

/// The one YAML document of a file of the repository.
pub fn parse(relative: &str) -> TestResult<Yaml> {
    let mut documents = YamlLoader::load_from_str(&read(relative)?)?;
    if documents.len() != 1 {
        return Err(format!("{relative} has {} YAML documents, not one", documents.len()).into());
    }
    Ok(documents.remove(0))
}

/// A job of a workflow.
pub struct Job {
    pub file: &'static str,
    /// The key of the job, which is also its name and so its status check.
    pub id: String,
    pub node: Yaml,
}

impl Job {
    pub fn steps(&self) -> TestResult<&[Yaml]> {
        steps_of(&self.node["steps"], &self.id)
    }

    /// The `run:` values of the job, one per `run:` step.
    pub fn commands(&self) -> TestResult<Vec<&str>> {
        Ok(self
            .steps()?
            .iter()
            .filter_map(|step| step["run"].as_str())
            .collect())
    }

    /// The command that gives the job its verdict: its last step.
    pub fn verdict_command(&self) -> TestResult<&str> {
        self.steps()?
            .last()
            .and_then(|step| step["run"].as_str())
            .ok_or_else(|| format!("the last step of {} runs no command", self.id).into())
    }

    /// The steps that use the action `action`, whatever its version.
    pub fn steps_using(&self, action: &str) -> TestResult<Vec<&Yaml>> {
        Ok(self
            .steps()?
            .iter()
            .filter(|step| action_of(step) == Some(action))
            .collect())
    }

    /// The one step that uses the action `action`.
    pub fn step_using(&self, action: &str) -> TestResult<&Yaml> {
        match self.steps_using(action)?[..] {
            [step] => Ok(step),
            ref steps => Err(format!("{} uses {action} {} times", self.id, steps.len()).into()),
        }
    }
}

fn steps_of<'a>(node: &'a Yaml, owner: &str) -> TestResult<&'a [Yaml]> {
    node.as_vec()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("{owner} has no steps").into())
}

/// The action of a `uses:` step, without its version.
pub fn action_of(step: &Yaml) -> Option<&str> {
    step["uses"]
        .as_str()
        .map(|uses| uses.split_once('@').map_or(uses, |(action, _)| action))
}

/// The jobs of a workflow. The name of a job is the status check `main` requires, so it is written
/// out and equals the key.
pub fn jobs(file: &'static str) -> TestResult<Vec<Job>> {
    let workflow = parse(file)?;
    let table = workflow["jobs"]
        .as_hash()
        .ok_or_else(|| format!("{file} has no jobs"))?;
    table
        .iter()
        .map(|(id, node)| {
            let id = id.as_str().ok_or("a job key is not a string")?.to_owned();
            assert_eq!(node["name"].as_str(), Some(id.as_str()), "{file}");
            Ok(Job {
                file,
                id,
                node: node.clone(),
            })
        })
        .collect()
}

pub fn job(file: &'static str, id: &str) -> TestResult<Job> {
    jobs(file)?
        .into_iter()
        .find(|job| job.id == id)
        .ok_or_else(|| format!("{file} has no job {id}").into())
}

pub fn all_jobs() -> TestResult<Vec<Job>> {
    let mut all = Vec::new();
    for file in WORKFLOWS {
        all.extend(jobs(file)?);
    }
    Ok(all)
}

/// The jobs whose names are the required status checks of `main`: all of `ci`, `pr` and
/// `approval`.
pub fn required_jobs() -> TestResult<Vec<Job>> {
    let mut all = jobs(CI)?;
    all.extend(jobs(PR)?);
    all.extend(jobs(APPROVAL)?);
    Ok(all)
}

pub fn action_steps(file: &str) -> TestResult<Vec<Yaml>> {
    Ok(steps_of(&parse(file)?["runs"]["steps"], file)?.to_vec())
}

/// Every step of every job and of every local action, with where it is.
pub fn every_step() -> TestResult<Vec<(String, Yaml)>> {
    let mut all = Vec::new();
    for job in all_jobs()? {
        for step in job.steps()? {
            all.push((format!("{} / {}", job.file, job.id), step.clone()));
        }
    }
    for file in ACTIONS {
        for step in action_steps(file)? {
            all.push((file.to_owned(), step));
        }
    }
    Ok(all)
}

/// A string, number or boolean as the text it was written as.
pub fn scalar(node: &Yaml) -> Option<String> {
    match node {
        Yaml::String(text) => Some(text.clone()),
        Yaml::Integer(number) => Some(number.to_string()),
        Yaml::Boolean(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// A list of scalars; nothing at all is an empty list.
pub fn strings(node: &Yaml) -> TestResult<Vec<String>> {
    if node.is_badvalue() {
        return Ok(Vec::new());
    }
    node.as_vec()
        .ok_or("not a list")?
        .iter()
        .map(|item| scalar(item).ok_or_else(|| "a list item is not a scalar".into()))
        .collect()
}

/// The entries of a mapping of scalars, in the order of the file; nothing at all is an empty
/// mapping.
pub fn entries(node: &Yaml) -> TestResult<Vec<(String, String)>> {
    if node.is_badvalue() {
        return Ok(Vec::new());
    }
    node.as_hash()
        .ok_or("not a mapping")?
        .iter()
        .map(|(key, value)| {
            let key = scalar(key).ok_or("a key is not a scalar")?;
            let value = scalar(value).ok_or_else(|| format!("{key} is not a scalar"))?;
            Ok((key, value))
        })
        .collect()
}

/// The keys of a mapping, in the order of the file.
pub fn keys(node: &Yaml) -> TestResult<Vec<String>> {
    node.as_hash()
        .ok_or("not a mapping")?
        .keys()
        .map(|key| scalar(key).ok_or_else(|| "a key is not a scalar".into()))
        .collect()
}

/// The checks a comma separated list names, as xtask reads it.
pub fn checks(list: &str) -> TestResult<Vec<Check>> {
    Ok(list
        .split(',')
        .map(parse_selectable)
        .collect::<Result<_, _>>()?)
}

/// The checks that a `… gate --only <list>` or `… gate --skip <list>` command runs, `tools`
/// included, or `None` for any other command.
pub fn gate_checks(command: &str) -> TestResult<Option<Vec<Check>>> {
    let arguments = command
        .strip_prefix(CACHED_XTASK)
        .or_else(|| command.strip_prefix(CARGO_XTASK))
        .and_then(|command| command.strip_prefix("gate"));
    let Some(arguments) = arguments else {
        return Ok(None);
    };
    let words: Vec<&str> = arguments.split_whitespace().collect();
    let selection = match words[..] {
        ["--only", list] => Selection {
            only: checks(list)?,
            skip: Vec::new(),
        },
        ["--skip", list] => Selection {
            only: Vec::new(),
            skip: checks(list)?,
        },
        _ => return Err(format!("`{command}` does not select its checks").into()),
    };
    Ok(Some(selection.checks()))
}

// AC: MP-00.2
#[test]
fn the_lists_name_every_file() -> TestResult {
    let names = |folder: &str| -> TestResult<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(root()?.join(folder))? {
            let name = entry?.file_name();
            let name = name.to_str().ok_or("a name is not UTF-8")?.to_owned();
            // Finder leaves these behind on macOS.
            if name != ".DS_Store" {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    };
    let workflows: Vec<String> = names(".github/workflows")?
        .iter()
        .map(|name| format!(".github/workflows/{name}"))
        .collect();
    assert_eq!(workflows, WORKFLOWS);
    let actions: Vec<String> = names(".github/actions")?
        .iter()
        .map(|name| format!(".github/actions/{name}/action.yml"))
        .collect();
    assert_eq!(actions, ACTIONS);
    Ok(())
}
