//! What R3 plays (spec §5.8, items 2 and 3): the ten fixed scenes of P08 and the 40 generated ones,
//! which controller plays which, and the groups their values are reported in (Decision 9).
//!
//! Both controllers play the same generated scenes; only the helper differs. No option picks a
//! scene or a seed.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail, ensure};
use motion_drive::Stage;
use motion_drive::sweep::{Plan, Setting};
use motion_formats::scene::{HelperSettings, Scene};
use motion_metrics::{check_scene_names, check_strikers};
use motion_tasks::imitation::files::Files;
use motion_tasks::imitation::generated;
use motion_tasks::imitation::settings::Settings;

/// The fixed scene the generated ones are made from.
const BASE: &str = "walk-shoves-1";

/// What drives the doll besides the clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controller {
    /// The checkpoint, with the helper of its level.
    Policy,
    /// P08's doll at the best setting of R1, without learning.
    R1Best,
}

impl Controller {
    /// The controller as the condition `controller` of a value names it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Policy => "policy",
            Self::R1Best => "r1_best",
        }
    }
}

/// One episode to play.
#[derive(Debug, Clone)]
pub struct Job {
    /// What plays it.
    pub controller: Controller,
    /// The scene, whose helper is already that of the controller.
    pub stage: Stage,
}

/// The groups of the values and the scenes that count in each, in the order of the spec's table:
/// `bumps`, `walks`, `shoves`, `generated-shoves`, then every fixed scene by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Groups(Vec<(String, Vec<String>)>);

impl Groups {
    /// Every group with the names of its scenes.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.0
            .iter()
            .map(|(group, scenes)| (group.as_str(), scenes.as_slice()))
    }

    /// Adds the group `name`; one without a scene, or with the name of a scene in `all`, is
    /// refused, since its values could not be told from those of the scene.
    fn add(&mut self, name: &str, scenes: Vec<String>, all: &[&Stage]) -> anyhow::Result<()> {
        ensure!(!scenes.is_empty(), "the group {name:?} has no scene");
        let taken = all
            .iter()
            .any(|s| s.scene.name.to_lowercase() == name.to_lowercase());
        ensure!(!taken, "a scene has the name of the group {name:?}");
        self.0.push((name.to_owned(), scenes));
        Ok(())
    }
}

/// The scenes of an evaluation, loaded and checked, with the helpers of their files.
#[derive(Debug, Clone)]
pub struct Scenes {
    /// The ten of P08 in the order of the plan, the punch scene last.
    pub fixed: Vec<Stage>,
    /// The generated ones.
    pub generated: Vec<Stage>,
    /// The groups of both.
    pub groups: Groups,
}

impl Scenes {
    /// Loads the scenes of `plan` below `root`, with the clips below the data folder of `settings`,
    /// and makes the generated ones.
    ///
    /// # Errors
    /// A scene that cannot be loaded or has no clip, one with another body or another walk than the
    /// run's, names that are not unlike each other or are those of a group, and a plan without a
    /// scene the generated ones can be made from.
    pub fn load(
        plan: &Plan,
        root: &Path,
        settings: &Settings,
        files: &Files,
        steps_per_second: u32,
    ) -> anyhow::Result<Self> {
        let data = root.join(&settings.data);
        let load = |file: &String| -> anyhow::Result<Stage> {
            // Part by part, so that a message has one kind of separator on Windows too.
            let path = root.join(file.split('/').collect::<PathBuf>());
            let stage = Stage::load(&path, root, &data)?;
            check_stage(&stage, settings, files)?;
            Ok(stage)
        };
        let all = |list: &[String]| list.iter().map(load).collect::<anyhow::Result<Vec<_>>>();
        let grid = all(&plan.grid_scenes)?;
        let others = all(&plan.other_scenes)?;
        let punch = load(&plan.punch.scene)?;
        let generated = generated_stages(&others, steps_per_second)?;
        let groups = groups(&grid, &others, &punch, &generated)?;
        let fixed = grid.into_iter().chain(others).chain([punch]).collect();
        Ok(Self {
            fixed,
            generated,
            groups,
        })
    }

    /// The episodes: the policy with `helper` on every scene, then the `best` setting of R1 on the
    /// generated ones, each put on the helper of the scene itself as in P08.
    #[must_use]
    pub fn jobs(&self, helper: Option<HelperSettings>, best: &Setting) -> Vec<Job> {
        let policy = self.fixed.iter().chain(&self.generated).map(|stage| Job {
            controller: Controller::Policy,
            stage: with_helper(stage, helper),
        });
        let r1_best = self.generated.iter().map(|stage| Job {
            controller: Controller::R1Best,
            stage: with_helper(stage, stage.scene.helper.map(|own| best.helper(&own))),
        });
        policy.chain(r1_best).collect()
    }

    /// The seeds of all scenes, sorted, each once.
    #[must_use]
    pub fn seeds(&self) -> Vec<u64> {
        let all = self.fixed.iter().chain(&self.generated);
        let mut seeds: Vec<u64> = all.map(|stage| stage.scene.seed).collect();
        seeds.sort_unstable();
        seeds.dedup();
        seeds
    }
}

/// `stage` with another helper; nothing else changes.
fn with_helper(stage: &Stage, helper: Option<HelperSettings>) -> Stage {
    let mut changed = stage.clone();
    changed.scene.helper = helper;
    changed
}

/// Refuses a scene the policy was not trained for: with another body, or with other bytes of the
/// walk than the run's.
fn check_stage(stage: &Stage, settings: &Settings, files: &Files) -> anyhow::Result<()> {
    let name = &stage.scene.name;
    ensure!(
        stage.body == files.body,
        "the scene {name} has the body {}, which is not the one of the run, {}",
        stage.scene.body,
        settings.body
    );
    let entries = stage.scene.clips.iter().flatten();
    let Some((entry, clip)) = entries.zip(&stage.clips).next() else {
        bail!("the scene {name} has no clip to follow");
    };
    ensure!(
        clip.sha256 == settings.clip_sha256,
        "the clip {} of the scene {name} has the hash {}, but the run was trained on {} \
         with {}",
        entry.file,
        clip.sha256,
        settings.clip,
        settings.clip_sha256
    );
    check_strikers(&stage.body).with_context(|| format!("the scene {name} cannot be measured"))
}

/// The generated scenes, made from the one of `others` called [`BASE`].
fn generated_stages(others: &[Stage], steps_per_second: u32) -> anyhow::Result<Vec<Stage>> {
    let Some(base) = others.iter().find(|stage| stage.scene.name == BASE) else {
        bail!("the plan has no scene {BASE:?}, which the generated scenes are made from");
    };
    ensure!(
        base.scene.helper.is_some(),
        "the scene {BASE:?} has no helper to put the best setting of R1 on"
    );
    let stage = |scene: Scene| Stage {
        scene,
        body: base.body.clone(),
        clips: base.clips.clone(),
    };
    let scenes = generated(&base.scene, &base.body, steps_per_second)
        .with_context(|| format!("cannot make the generated scenes from {BASE:?}"))?;
    Ok(scenes.into_iter().map(stage).collect())
}

/// The groups of Decision 9: the grid's scenes are the `bumps`, with the other walks they are the
/// `walks`, and those of the others with shoves are the `shoves`. The punch is in none.
fn groups(
    grid: &[Stage],
    others: &[Stage],
    punch: &Stage,
    generated: &[Stage],
) -> anyhow::Result<Groups> {
    let fixed: Vec<&Stage> = grid.iter().chain(others).chain([punch]).collect();
    let all: Vec<&Stage> = fixed.iter().copied().chain(generated).collect();
    let named: Vec<(&str, &str)> = all
        .iter()
        .map(|stage| (stage.scene.name.as_str(), "the evaluation"))
        .collect();
    check_scene_names(&named)?;
    let name = |stage: &Stage| stage.scene.name.clone();
    let has_shoves = |stage: &&Stage| stage.scene.shoves.as_ref().is_some_and(|s| !s.is_empty());
    let mut groups = Groups(Vec::new());
    for (group, scenes) in [
        ("bumps", grid.iter().map(name).collect()),
        ("walks", grid.iter().chain(others).map(name).collect()),
        (
            "shoves",
            others.iter().filter(has_shoves).map(name).collect(),
        ),
        ("generated-shoves", generated.iter().map(name).collect()),
    ] {
        groups.add(group, scenes, &all)?;
    }
    let single = fixed.iter().map(|stage| (name(stage), vec![name(stage)]));
    groups.0.extend(single);
    Ok(groups)
}

#[cfg(test)]
mod tests;
