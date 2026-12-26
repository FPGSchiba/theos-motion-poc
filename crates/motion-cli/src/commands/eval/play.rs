//! The evaluation loop (Decision 8): a trained policy plays episodes of the standing task, in
//! parallel, each decided by its seed alone.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use motion_env::{Environment, Outcome, scale_action};
use motion_formats::FormatName;
use motion_formats::FormatVersion;
use motion_formats::body::Body;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{EndReason, Header};
use motion_policy::Policy;
use motion_record::{FileRecorder, Recorder};
use motion_tasks::standing::settings::Settings;
use motion_tasks::standing::{Ending, Standing};
use rayon::prelude::*;

/// The parts of a recording's header that come from the run, not from the episode.
#[derive(Debug, Clone)]
pub struct HeaderParts {
    /// What drove the motors: `policy <run>/<checkpoint>`.
    pub controller: String,
    /// The full git commit of the code that ran.
    pub commit: String,
}

/// How one episode went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Played {
    /// The episode's seed.
    pub seed: u64,
    /// The physics steps it ran, the last one included.
    pub steps: u32,
    /// How it ended.
    pub ending: Ending,
}

/// The name of the recording of episode `index` (in seed order).
#[must_use]
pub fn recording_name(index: usize) -> String {
    format!("episode-{index:04}.episode.msgpack")
}

/// Plays one episode for each of `seeds` on a pool of `threads` threads, and records each into
/// `record`, when given, as [`recording_name`]. The results are in the order of `seeds`; the time
/// is the wall time of all episodes.
///
/// # Errors
/// A pool that cannot be built, or the first episode that fails: the task, the policy or a
/// recording.
pub fn play_all(
    policy: &Policy,
    settings: &Settings,
    base: &Body,
    seeds: &[u64],
    threads: usize,
    record: Option<&Path>,
    header: &HeaderParts,
) -> anyhow::Result<(Vec<Played>, Duration)> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .context("cannot build the pool of threads")?;
    let began = Instant::now();
    let played = pool.install(|| {
        seeds
            .par_iter()
            .enumerate()
            .map(|(index, &seed)| {
                let path = record.map(|folder| folder.join(recording_name(index)));
                play(policy, settings, base, seed, path, header)
                    .with_context(|| format!("episode {index} (seed {seed})"))
            })
            .collect::<anyhow::Result<Vec<_>>>()
    })?;
    Ok((played, began.elapsed()))
}

/// The end reason of a recording: a broken episode was stopped by the evaluation.
fn end_reason(ending: Ending) -> EndReason {
    match ending {
        Ending::Survived => EndReason::Finished,
        Ending::Fell => EndReason::Fell,
        Ending::Broken => EndReason::Stopped,
    }
}

/// The header of the episode `env` has just been reset to.
fn header_of(env: &Standing, parts: &HeaderParts) -> anyhow::Result<Header> {
    let info = env
        .episode()
        .ok_or_else(|| anyhow!("the task has no episode after `reset`"))?;
    let delay = ConditionValue::Number(f64::from(info.delay_steps));
    let conditions = BTreeMap::from([("control_delay_steps".to_owned(), delay)]);
    let physics = env
        .physics()
        .ok_or_else(|| anyhow!("the standing task has no physics settings"))?;
    Ok(Header {
        format: FormatName::default(),
        version: FormatVersion::default(),
        body: info.body.clone(),
        scene: info.scene.clone(),
        clips: Vec::new(),
        controller: parts.controller.clone(),
        conditions: Some(Conditions::new(conditions)),
        physics: physics.clone(),
        commit: parts.commit.clone(),
        rewards: env.reward_terms().to_vec(),
        start: env.start().to_vec(),
    })
}

/// Plays the episode of `seed`: the policy's output, scaled, drives the task until it ends.
fn play(
    policy: &Policy,
    settings: &Settings,
    base: &Body,
    seed: u64,
    record: Option<PathBuf>,
    parts: &HeaderParts,
) -> anyhow::Result<Played> {
    let mut env = Standing::new(settings.clone(), base.clone())?;
    let layout = env.layout().clone();
    let mut observation = vec![0.0; layout.observation_size()];
    let mut action = vec![0.0; layout.action_size()];
    let mut rewards = vec![0.0; env.reward_terms().len()];
    env.reset(seed, &mut observation)?;
    let mut recorder = match record {
        Some(path) => Some(Box::new(FileRecorder::create(
            path,
            &header_of(&env, parts)?,
        )?)),
        None => None,
    };
    let mut steps: u32 = 0;
    loop {
        let output = policy.act(&observation)?;
        scale_action(&layout, &output, &mut action)?;
        let outcome = env.step(&action, &mut observation, &mut rewards)?;
        steps += 1;
        if let Some(recorder) = recorder.as_mut() {
            recorder.step(env.last_step())?;
        }
        if outcome != Outcome::Running {
            break;
        }
    }
    let ending = env
        .ending()
        .ok_or_else(|| anyhow!("the episode stopped without an ending"))?;
    if let Some(recorder) = recorder {
        recorder.finish(end_reason(ending))?;
    }
    Ok(Played {
        seed,
        steps,
        ending,
    })
}
