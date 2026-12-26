//! Who drove the doll of a recording: its first motor targets must be those of the clip with the
//! correction of the expected checkpoint, worked out here from the files of that checkpoint.

use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;

use motion_drive::Stage;
use motion_env::{Environment, scale_action};
use motion_formats::episode::{EpisodeReader, Header, Step, Target};
use motion_policy::{Policy, World};
use motion_sim::settings::standard;
use motion_tasks::imitation::files::Files;
use motion_tasks::imitation::reference::targets;
use motion_tasks::imitation::settings::Settings;
use motion_tasks::imitation::{Imitation, Task, corrected};

use crate::repo::Repo;
use crate::{FIXED, ResultOf, TestResult};

/// Checks the ten recordings in `folder` against the checkpoint `iteration` of `level`.
pub fn check(repo: &Repo, folder: &str, iteration: u32, level: usize) -> TestResult {
    let config = std::fs::read_to_string(repo.path("runs/imitation/config.toml"))?;
    let settings = Settings::from_training_config(&config)?;
    let files = Files::load(&settings, repo.root())?;
    let mut env = Imitation::new(Arc::new(Task::new(settings, level, files)?))?;
    let checkpoint = repo.path(&format!("runs/imitation/checkpoints/{iteration:06}"));
    let policy = Policy::load(&checkpoint, env.layout(), World::Rapier(&standard()))?;
    for name in FIXED {
        let path = repo.path(&format!("{folder}/{name}.episode.msgpack"));
        let (header, first) = first_step(&path)?;
        let expected = first_targets(repo, &mut env, &policy, header)?;
        assert_eq!(bits(&first.targets), bits(&expected), "{name}");
    }
    Ok(())
}

fn first_step(path: &Path) -> ResultOf<(Header, Step)> {
    let mut reader = EpisodeReader::new(BufReader::new(std::fs::File::open(path)?))?;
    let step = reader.next().ok_or("a step")??;
    Ok((reader.header().clone(), step))
}

/// What `policy` asks of the motors in the first step of the recorded scene.
fn first_targets(
    repo: &Repo,
    env: &mut Imitation,
    policy: &Policy,
    header: Header,
) -> ResultOf<Vec<Target>> {
    let layout = env.layout().clone();
    let stage = Stage::of_scene(header.scene, repo.root(), &repo.path("data"))?;
    let mut observation = vec![0.0; layout.observation_size()];
    env.reset_to(stage, &mut observation)?;
    let mut correction = vec![0.0; layout.action_size()];
    scale_action(&layout, &policy.act(&observation)?, &mut correction)?;
    let mut expected = targets(env.driver().ok_or("a driver")?, &header.body, 0);
    let axes = header.body.joints.iter().flat_map(|joint| &joint.axes);
    for ((target, by), axis) in expected.iter_mut().zip(correction).zip(axes) {
        target.angle = corrected(target.angle, by, &axis.limits);
    }
    Ok(expected)
}

fn bits(targets: &[Target]) -> Vec<(u32, u32)> {
    let of = |target: &Target| (target.angle.to_bits(), target.velocity.to_bits());
    targets.iter().map(of).collect()
}
