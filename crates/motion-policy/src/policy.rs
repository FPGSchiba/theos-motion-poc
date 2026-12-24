//! A checkpoint folder loaded and playable.

use std::fs;
use std::io::{Cursor, ErrorKind};
use std::path::Path;
use std::sync::Arc;

use motion_formats::layout::{self, Layout};
use motion_formats::physics::PhysicsSettings;
use tract_onnx::prelude::*;

use crate::error::PolicyError;

const LAYOUT_FILE: &str = "layout.json";
const NETWORK_FILE: &str = "policy.onnx";
const PHYSICS_FILE: &str = "physics.json";

/// The world a policy will be played in.
#[derive(Debug, Clone, Copy)]
pub enum World<'a> {
    /// A Rapier world with these settings; the checkpoint must have been trained with them.
    Rapier(&'a PhysicsSettings),
    /// No Rapier world; the checkpoint must have no physics settings.
    NoRapier,
}

/// A trained policy, ready to answer.
pub struct Policy {
    layout: Layout,
    model: Arc<TypedRunnableModel>,
}

impl std::fmt::Debug for Policy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Policy")
            .field("layout", &self.layout.name)
            .finish_non_exhaustive()
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, PolicyError> {
    fs::read(path).map_err(|source| PolicyError::Read {
        path: path.to_path_buf(),
        source,
    })
}

/// Reads a UTF-8 file; other bytes are a `Read` error of the kind `InvalidData`.
fn read_text(path: &Path) -> Result<String, PolicyError> {
    fs::read_to_string(path).map_err(|source| PolicyError::Read {
        path: path.to_path_buf(),
        source,
    })
}

fn describe(layout: &Layout) -> String {
    format!("{} v{}", layout.name, layout.layout_version)
}

fn check_physics(folder: &Path, world: World<'_>) -> Result<(), PolicyError> {
    let path = folder.join(PHYSICS_FILE);
    let stored = match read_text(&path) {
        Ok(text) => Some(text),
        Err(PolicyError::Read { source, .. }) if source.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    match (world, stored) {
        (World::NoRapier, None) => Ok(()),
        (World::NoRapier, Some(_)) => Err(PolicyError::PhysicsUnexpected { path }),
        (World::Rapier(_), None) => Err(PolicyError::PhysicsMissing { path }),
        (World::Rapier(current), Some(text)) => {
            let stored = PhysicsSettings::from_json(&text)
                .map_err(|source| PolicyError::Format { path, source })?;
            let keys = stored.differences(current);
            if keys.is_empty() {
                Ok(())
            } else {
                Err(PolicyError::PhysicsDiffers { keys })
            }
        }
    }
}

fn network_error(path: &Path, error: &TractError) -> PolicyError {
    PolicyError::Network {
        path: path.to_path_buf(),
        message: format!("{error:#}"),
    }
}

/// Size of the second dimension of input 0 or output 0 of the optimised network.
fn width(model: &TypedModel, path: &Path, output: bool) -> Result<usize, PolicyError> {
    let fact = if output {
        let outlet = model
            .output_outlets()
            .map_err(|e| network_error(path, &e))?[0];
        model.outlet_fact(outlet)
    } else {
        model.input_fact(0)
    }
    .map_err(|e| network_error(path, &e))?;
    let which = if output { "output" } else { "input" };
    match fact.shape.dims() {
        [_, columns] => columns
            .to_i64()
            .ok()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| PolicyError::Network {
                path: path.to_path_buf(),
                message: format!("the {which} has no fixed size per row"),
            }),
        dims => Err(PolicyError::Network {
            path: path.to_path_buf(),
            message: format!("the {which} has {} dimensions, expected 2", dims.len()),
        }),
    }
}

fn check_size(what: &'static str, found: usize, expected: usize) -> Result<(), PolicyError> {
    if found == expected {
        Ok(())
    } else {
        Err(PolicyError::NetworkSize {
            what,
            found,
            expected,
        })
    }
}

fn load_network(path: &Path, layout: &Layout) -> Result<Arc<TypedRunnableModel>, PolicyError> {
    let bytes = read_file(path)?;
    let model = tract_onnx::onnx()
        .model_for_read(&mut Cursor::new(bytes))
        .and_then(InferenceModelExt::into_optimized)
        .map_err(|e| network_error(path, &e))?;
    check_size(
        "observations",
        width(&model, path, false)?,
        layout.observation_size(),
    )?;
    check_size("actions", width(&model, path, true)?, layout.action_size())?;
    model.into_runnable().map_err(|e| network_error(path, &e))
}

impl Policy {
    /// Loads the checkpoint in `folder`.
    ///
    /// Refuses, in this order: an unreadable or invalid `layout.json`; a layout other than
    /// `expected_layout`; physics settings that do not fit `world`; a `policy.onnx` that cannot
    /// be read or run; a network whose sizes are not the layout's.
    ///
    /// # Errors
    /// The first refusal above, as a [`PolicyError`].
    pub fn load(
        folder: &Path,
        expected_layout: &Layout,
        world: World<'_>,
    ) -> Result<Self, PolicyError> {
        let layout_path = folder.join(LAYOUT_FILE);
        let text = read_text(&layout_path)?;
        let layout = layout::load(&text).map_err(|source| PolicyError::Format {
            path: layout_path,
            source,
        })?;
        if &layout != expected_layout {
            return Err(PolicyError::LayoutDiffers {
                found: describe(&layout),
                expected: describe(expected_layout),
            });
        }
        check_physics(folder, world)?;
        let model = load_network(&folder.join(NETWORK_FILE), &layout)?;
        Ok(Self { layout, model })
    }

    /// The layout the policy was trained with.
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Actions in -1 to 1 for the observations of one or more characters, row after row.
    ///
    /// An empty slice gives no actions.
    ///
    /// # Errors
    /// [`PolicyError::Length`] when the length is no multiple of the observation size,
    /// [`PolicyError::NotFinite`] for a number that is not finite, in or out, and
    /// [`PolicyError::Inference`] when `tract` fails.
    pub fn act(&self, observations: &[f32]) -> Result<Vec<f32>, PolicyError> {
        let size = self.layout.observation_size();
        let outputs = self.layout.action_size();
        if size == 0 || !observations.len().is_multiple_of(size) {
            return Err(PolicyError::Length {
                found: observations.len(),
                size,
            });
        }
        check_finite("observation", observations, size)?;
        let rows = observations.len() / size;
        if rows == 0 {
            return Ok(Vec::new());
        }
        let inference = |message: String| PolicyError::Inference { message };
        let input = tract_ndarray::Array2::from_shape_vec((rows, size), observations.to_vec())
            .map_err(|e| inference(e.to_string()))?;
        let result = self
            .model
            .run(tvec!(Tensor::from(input).into()))
            .map_err(|e| inference(format!("{e:#}")))?;
        let actions = result[0]
            .try_as_plain_ram()
            .and_then(|plain| plain.as_slice::<f32>().map(<[f32]>::to_vec))
            .map_err(|e| inference(format!("{e:#}")))?;
        if actions.len() != rows * outputs {
            return Err(inference(format!(
                "the network gave {} numbers, expected {}",
                actions.len(),
                rows * outputs
            )));
        }
        check_finite("action", &actions, outputs)?;
        Ok(actions)
    }
}

fn check_finite(what: &'static str, values: &[f32], columns: usize) -> Result<(), PolicyError> {
    match values.iter().position(|v| !v.is_finite()) {
        Some(index) => Err(PolicyError::NotFinite {
            what,
            row: index / columns,
            column: index % columns,
        }),
        None => Ok(()),
    }
}
