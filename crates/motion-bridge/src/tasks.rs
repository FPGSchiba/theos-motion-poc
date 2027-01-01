//! The tasks a module offers to Python, by name.

use motion_env::{EnvError, Factory};
use pyo3::PyResult;
use pyo3::exceptions::PyValueError;

/// A task that Python can ask for by name.
#[derive(Debug, Clone, Copy)]
pub struct Task {
    /// The name given to `make`.
    pub name: &'static str,
    /// Reads the task's config text, which nothing else interprets, and returns the factory of
    /// its environments.
    pub factory: fn(config: &str) -> Result<Factory, EnvError>,
}

/// The shipped tasks, one line per task.
pub const TASKS: &[Task] = &[
    Task {
        name: "standing",
        factory: motion_tasks::standing::factory,
    },
    Task {
        name: "imitation",
        factory: motion_tasks::imitation::factory,
    },
    Task {
        name: "strike",
        factory: motion_tasks::strike::factory,
    },
];

/// The task called `name`; the error lists the known ones.
pub(crate) fn find<'a>(tasks: &'a [Task], name: &str) -> PyResult<&'a Task> {
    tasks.iter().find(|task| task.name == name).ok_or_else(|| {
        let known: Vec<String> = tasks
            .iter()
            .map(|task| format!("`{}`", task.name))
            .collect();
        PyValueError::new_err(if known.is_empty() {
            format!("unknown task `{name}`: this module has no tasks yet")
        } else {
            format!(
                "unknown task `{name}`; the known tasks are {}",
                known.join(", ")
            )
        })
    })
}
