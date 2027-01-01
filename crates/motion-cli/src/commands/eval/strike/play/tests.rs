//! Tests of the strikes and the player, with the policy of the fixture's run and the synthetic clips.
//! The policy is trained for four tiny iterations only, so nothing here says how good one is.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use motion_drive::episode::{self, Setup};
use motion_env::Environment;
use motion_formats::conditions::Conditions;
use motion_formats::results::Measure;
use motion_metrics::aim_measures;
use motion_policy::{Policy, World};
use motion_tasks::strike::StrikeEnv;

use super::*;
use crate::commands::eval::play::HeaderParts;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

const CONFIG: &str = include_str!("../../../../../tests/fixtures/strike-run/config.toml");
const DATA: &str = "crates/motion-cli/tests/fixtures/imitation-data";
const CHECKPOINT: &str = "crates/motion-cli/tests/fixtures/strike-run/checkpoints/000004";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The player of the fixture's checkpoint 4, of level 2, with the 100 strikes.
fn player() -> ResultOf<(Player, Vec<Asked>)> {
    let mut settings = Settings::from_training_config(CONFIG)?;
    DATA.clone_into(&mut settings.data);
    let level = settings.levels[1];
    let files = Files::load(&settings, &root())?;
    let physics = motion_sim::settings::standard();
    let strikes = strikes(&settings, &files, &physics)?;
    let task = Arc::new(Task::new(settings, 2, files)?);
    let env = StrikeEnv::new(Arc::clone(&task))?;
    let player = Player {
        policy: Policy::load(
            &root().join(CHECKPOINT),
            env.layout(),
            World::Rapier(&physics),
        )?,
        task,
        level_number: 2,
        level,
        physics,
        header: HeaderParts {
            controller: "policy run/4".to_owned(),
            commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        },
        recordings: BTreeMap::new(),
    };
    Ok((player, strikes))
}

/// A helper unlike that of the run.
fn other(helper: HelperSettings) -> HelperSettings {
    HelperSettings {
        max_side_force: 350.0,
        max_upright_torque: 300.0,
        ..helper
    }
}

/// The values of one episode, each number as its bits.
fn bits(totals: &Totals, aimed: &Aimed) -> ResultOf<Vec<(String, u64)>> {
    let none = Conditions::new(BTreeMap::new());
    let of = |m: Measure| (m.name, m.value.to_bits());
    let mut values = totals.measures(&none)?;
    values.extend(aim_measures(std::slice::from_ref(aimed), 60, &none));
    Ok(values.into_iter().map(of).collect())
}

// AC: MP-12.2
#[test]
fn both_controllers_get_the_same_strikes_and_targets_but_for_the_helper() -> TestResult {
    let (player, strikes) = player()?;
    let full = player.task.helper().ok_or("a helper")?;
    let jobs = jobs(&strikes, None, other(full));
    assert_eq!(jobs.len(), 200);
    let (policy, doll) = jobs.split_at(100);
    for ((policy, doll), strike) in policy.iter().zip(doll).zip(&strikes) {
        assert_eq!(policy.controller, Controller::Policy);
        assert_eq!(doll.controller, Controller::NoLearning);
        assert_eq!(policy.asked.stage.scene.helper, None);
        assert_eq!(doll.asked.stage.scene.helper, Some(other(full)));
        for job in [policy, doll] {
            let same = job.asked.with_helper(None);
            assert_eq!(same.stage.scene, strike.stage.scene);
            assert_eq!(same.stage.body, strike.stage.body);
            assert_eq!(same.planned, strike.planned);
            assert_eq!(same.aim, strike.aim);
        }
    }
    Ok(())
}

// AC: MP-12.2
#[test]
fn the_policy_is_told_the_target_it_is_judged_by() -> TestResult {
    let (player, strikes) = player()?;
    let mut env = StrikeEnv::new(Arc::clone(&player.task))?;
    let mut observation = vec![0.0; env.layout().observation_size()];
    for asked in strikes {
        let Asked {
            stage,
            planned,
            aim,
        } = asked;
        env.reset_to_plan(stage, vec![planned], &mut observation)?;
        let goal = env.goal().ok_or("a goal")?;
        assert_eq!(goal.len(), 1);
        assert_eq!(goal[0].target, aim.target);
        assert_eq!(
            (aim.due_step, aim.notice_steps),
            (planned.due, planned.notice)
        );
    }
    Ok(())
}

// AC: MP-12.2
#[test]
fn no_learning_is_the_doll_of_p08_and_the_policy_is_not() -> TestResult {
    let (player, strikes) = player()?;
    let full = player.task.helper().ok_or("a helper")?;
    let jobs = jobs(&strikes[..1], Some(full), full);
    let results = player.play_all(&jobs, 1)?;
    let Asked { stage, aim, .. } = &jobs[1].asked;
    let setup = Setup {
        settings: &player.physics,
        commit: &player.header.commit,
        conditions: None,
    };
    let p08 = episode::run(stage, &setup, None)?;
    let totals = Totals::of(&Input {
        episode: &p08.episode,
        strikes: StrikeMode::Attempts(&[aim.attempt()]),
        reference: p08.reference.as_ref(),
    })?;
    let expected = bits(&totals, &Aimed::of(&p08.episode, aim)?)?;
    assert_eq!(bits(&results[1].totals, &results[1].aimed)?, expected);
    // The helper is the same, so it is the correction that makes the difference.
    assert_ne!(bits(&results[0].totals, &results[0].aimed)?, expected);
    Ok(())
}

// AC: MP-12.2
#[test]
fn a_strike_that_cannot_start_is_refused_for_either_controller() -> TestResult {
    let (player, strikes) = player()?;
    let full = player.task.helper().ok_or("a helper")?;
    for mut job in jobs(&strikes[..1], Some(full), full) {
        player.check(std::slice::from_ref(&job))?;
        job.asked.stage.scene.steps = 0;
        let error = player.check(&[job]).expect_err("no steps");
        assert!(format!("{error:#}").contains("strike-001"), "{error:#}");
    }
    Ok(())
}
