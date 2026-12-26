//! Tests of the player, with the policy of the fixture's run and the synthetic walk. The policy is
//! trained for four tiny iterations only, so nothing here says how good one is.

use std::path::Path;

use motion_formats::results::Measure;
use motion_policy::World;
use motion_tasks::imitation::files::Files;
use motion_tasks::imitation::settings::Settings;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

const CONFIG: &str = include_str!("../../../../../tests/fixtures/imitation-run/config.toml");
const DATA: &str = "crates/motion-cli/tests/fixtures/imitation-data";
const CHECKPOINT: &str = "crates/motion-cli/tests/fixtures/imitation-run/checkpoints/000004";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The player of the fixture's checkpoint 4, of level 2.
fn player() -> ResultOf<Player> {
    let mut settings = Settings::from_training_config(CONFIG)?;
    DATA.clone_into(&mut settings.data);
    let level = settings.levels[1];
    let files = Files::load(&settings, &root())?;
    let task = Arc::new(Task::new(settings, 2, files)?);
    let physics = motion_sim::settings::standard();
    let layout = Imitation::new(Arc::clone(&task))?.layout().clone();
    let policy = Policy::load(&root().join(CHECKPOINT), &layout, World::Rapier(&physics))?;
    Ok(Player {
        task,
        policy,
        level_number: 2,
        level,
        physics,
        header: HeaderParts {
            controller: "policy run/4".to_owned(),
            commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        },
        recordings: BTreeMap::new(),
    })
}

/// The flat walk of the repository, cut to 2 s, with the helper of its file.
fn stage() -> ResultOf<Stage> {
    let file = root().join("scenes/walk-flat.scene.ron");
    let mut stage = Stage::load(&file, &root(), &root().join(DATA))?;
    stage.scene.steps = 120;
    Ok(stage)
}

/// The values of `totals`, each number as its bits.
fn bits(totals: &Totals) -> ResultOf<Vec<(String, u64)>> {
    let of = |m: Measure| (m.name, m.value.to_bits());
    let values = totals.measures(&Conditions::new(BTreeMap::new()))?;
    Ok(values.into_iter().map(of).collect())
}

// AC: MP-10.3
#[test]
fn r1_best_is_the_doll_of_p08_and_the_policy_is_not() -> TestResult {
    let (player, stage) = (player()?, stage()?);
    let job = |controller| Job {
        controller,
        stage: stage.clone(),
    };
    let jobs = [job(Controller::R1Best), job(Controller::Policy)];
    let results = player.play_all(&jobs, 1)?;
    let setup = Setup {
        settings: &player.physics,
        commit: &player.header.commit,
        conditions: None,
    };
    let p08 = episode::run(&stage, &setup, None)?;
    let expected = bits(&Totals::of(&Input {
        episode: &p08.episode,
        strikes: StrikeMode::Search,
        reference: p08.reference.as_ref(),
    })?)?;
    assert_eq!(bits(&results[0].totals)?, expected);
    // The helper is the same, so it is the correction that makes the difference.
    assert_ne!(bits(&results[1].totals)?, expected);
    Ok(())
}

// AC: MP-10.3
#[test]
fn a_scene_that_cannot_start_is_refused_for_either_controller() -> TestResult {
    let player = player()?;
    for controller in [Controller::Policy, Controller::R1Best] {
        let mut job = Job {
            controller,
            stage: stage()?,
        };
        player.check(std::slice::from_ref(&job))?;
        job.stage.scene.steps = 0;
        let error = player.check(&[job]).expect_err("no steps");
        assert!(format!("{error:#}").contains("walk-flat"), "{error:#}");
    }
    Ok(())
}

// AC: MP-10.3
#[test]
fn an_evaluation_ends_as_an_episode_of_p08_and_is_never_lost() {
    for (ending, reason) in [
        (Ending::Survived, EndReason::Finished),
        (Ending::Fell, EndReason::Fell),
        (Ending::Broken, EndReason::Stopped),
    ] {
        assert_eq!(end_reason(Some(ending)).ok(), Some(reason));
    }
    for wrong in [Some(Ending::Lost), None] {
        assert!(end_reason(wrong).is_err(), "{wrong:?}");
    }
}
