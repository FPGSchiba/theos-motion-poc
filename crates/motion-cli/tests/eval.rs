//! `motion eval` on the real binary, run from the root of the repository (for the body file) on a
//! copy of the synthetic run folder `tests/fixtures/standing-run`.

#![cfg(test)]

use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motion_env::episode_seed;
use motion_formats::body;
use motion_formats::conditions::ConditionValue;
use motion_formats::episode::{EndReason, EpisodeReader};
use motion_formats::results::{self, Measure, Question, Results};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The names and units of spec §5.9.
const VALUES: [(&str, &str); 9] = [
    ("episodes", "count"),
    ("survived", "count"),
    ("falls", "count"),
    ("broken", "count"),
    ("mean_seconds_standing", "s"),
    ("eval_steps_per_second", "steps/s"),
    ("train_steps_per_second", "steps/s"),
    ("train_collect_steps_per_second", "steps/s"),
    ("train_env_steps", "count"),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// A temporary folder with a copy of the fixture in `run`.
fn copy() -> Result<(tempfile::TempDir, PathBuf), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let run = temp.path().join("run");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/standing-run");
    copy_dir(&fixture, &run)?;
    Ok((temp, run))
}

/// `motion eval standing --run <run> --episodes 4 --seconds 2 --out <out>` and `more`.
fn eval(run: &Path, out: &Path, more: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_motion"))
        .current_dir(root())
        .args(["eval", "standing", "--run"])
        .arg(run)
        .args(["--episodes", "4", "--seconds", "2", "--out"])
        .arg(out)
        .args(more)
        .output()
}

fn succeeded(output: &Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "motion eval failed: {stderr}");
}

fn load(path: &Path) -> Result<Results, Box<dyn std::error::Error>> {
    Ok(results::load(&fs::read_to_string(path)?)?)
}

fn value<'a>(results: &'a Results, name: &str) -> &'a Measure {
    results
        .values
        .iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no value {name}"))
}

// AC: MP-09.3
#[test]
fn writes_the_results_of_r2() -> TestResult {
    let (temp, run) = copy()?;
    let out = temp.path().join("r2.json");
    succeeded(&eval(&run, &out, &["--threads", "2"])?);
    let results = load(&out)?;
    assert_eq!(results.question, Some(Question::R2));
    let seeds: Vec<u64> = (0..4).map(|i| episode_seed(9000, 0, i)).collect();
    assert_eq!(results.seeds, seeds);
    assert_eq!(results.values.len(), VALUES.len());
    for (name, unit) in VALUES {
        assert_eq!(value(&results, name).unit, unit, "{name}");
    }
    assert!((value(&results, "episodes").value - 4.0).abs() < 1e-12);
    let ends: f64 = ["survived", "falls", "broken"]
        .iter()
        .map(|name| value(&results, name).value)
        .sum();
    assert!((ends - 4.0).abs() < 1e-12, "{ends}");
    let standing = value(&results, "mean_seconds_standing").value;
    assert!(standing > 0.0 && standing <= 2.0, "{standing}");
    let checkpoint = value(&results, "train_env_steps").conditions.clone();
    let checkpoint = checkpoint.ok_or("conditions")?;
    assert_eq!(
        checkpoint.get("checkpoint"),
        Some(&ConditionValue::Number(4.0))
    );
    assert!((value(&results, "train_env_steps").value - 768.0).abs() < 1e-12);
    Ok(())
}

/// The scene seed, the steps and the end reason of one episode file.
type Recorded = (u64, u32, EndReason);

/// Per episode file of a folder, sorted by file name (the seed order): the scene seed of the header
/// and the steps and reason of the end record.
fn recorded(folder: &Path) -> Result<Vec<Recorded>, Box<dyn std::error::Error>> {
    let mut paths: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    paths.sort();
    let mut episodes = Vec::new();
    for path in paths {
        let mut reader = EpisodeReader::new(BufReader::new(fs::File::open(path)?))?;
        let seed = reader.header().scene.seed;
        reader.by_ref().collect::<Result<Vec<_>, _>>()?;
        let end = reader.end().ok_or("no end record")?;
        episodes.push((seed, end.steps, end.reason));
    }
    Ok(episodes)
}

// AC: MP-09.3
#[test]
fn the_values_do_not_depend_on_the_threads() -> TestResult {
    let (temp, run) = copy()?;
    let [one, four] = ["one.json", "four.json"].map(|name| temp.path().join(name));
    let [rec_one, rec_four] = ["rec-one", "rec-four"].map(|name| temp.path().join(name));
    let record = |folder: &Path| folder.to_string_lossy().into_owned();
    succeeded(&eval(
        &run,
        &one,
        &["--threads", "1", "--record", &record(&rec_one)],
    )?);
    succeeded(&eval(
        &run,
        &four,
        &["--threads", "4", "--record", &record(&rec_four)],
    )?);
    // Every episode file, in seed order: the scene seed, the steps and the reason of its end.
    let episodes = recorded(&rec_one)?;
    assert_eq!(episodes.len(), 4);
    assert_eq!(episodes, recorded(&rec_four)?);
    let (one, four) = (load(&one)?, load(&four)?);
    let seeds: Vec<u64> = episodes.iter().map(|(seed, _, _)| *seed).collect();
    assert_eq!(seeds, one.seeds);
    assert_eq!(one.seeds, four.seeds);
    assert_eq!(one.values.len(), four.values.len());
    let names = |r: &Results| r.values.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&one), names(&four));
    for (a, b) in one.values.iter().zip(&four.values) {
        assert_eq!(a.name, b.name);
        if a.name == "eval_steps_per_second" {
            let threads = |m: &Measure| {
                m.conditions
                    .as_ref()
                    .and_then(|c| c.get("threads"))
                    .cloned()
            };
            assert_eq!(threads(a), Some(ConditionValue::Number(1.0)));
            assert_eq!(threads(b), Some(ConditionValue::Number(4.0)));
            continue;
        }
        assert_eq!(a.value.to_bits(), b.value.to_bits(), "{}", a.name);
        assert_eq!(a.conditions, b.conditions, "{}", a.name);
    }
    Ok(())
}

// AC: MP-09.3
#[test]
fn zero_threads_is_a_usage_error_and_writes_nothing() -> TestResult {
    let (temp, run) = copy()?;
    let out = temp.path().join("r2.json");
    let output = eval(&run, &out, &["--threads", "0"])?;
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.exists());
    Ok(())
}

// AC: MP-09.3
#[test]
fn a_checkpoint_with_other_physics_is_refused() -> TestResult {
    let (temp, run) = copy()?;
    let physics = run.join("checkpoints/000004/physics.json");
    let text = fs::read_to_string(&physics)?;
    let edited = text.replace(
        "\"internal_pgs_iterations\":2",
        "\"internal_pgs_iterations\":1",
    );
    assert_ne!(edited, text);
    fs::write(&physics, edited)?;
    let out = temp.path().join("r2.json");
    let record = temp.path().join("episodes");
    let output = eval(&run, &out, &["--record", &record.to_string_lossy()])?;
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("internal_pgs_iterations"), "{stderr}");
    assert!(!out.exists() && !record.exists());
    Ok(())
}

// AC: MP-09.3
#[test]
fn record_writes_one_episode_file_per_episode() -> TestResult {
    let (temp, run) = copy()?;
    let out = temp.path().join("r2.json");
    let record = temp.path().join("new").join("episodes");
    succeeded(&eval(&run, &out, &["--record", &record.to_string_lossy()])?);
    let results = load(&out)?;
    let base = body::load(&fs::read_to_string(root().join("bodies/human.body.ron"))?)?;
    let mut names: Vec<_> = fs::read_dir(&record)?
        .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()?;
    names.sort();
    assert_eq!(names.len(), 4, "{names:?}");
    let mut steps = 0_u32;
    for (name, seed) in names.iter().zip(&results.seeds) {
        let file = fs::File::open(record.join(name))?;
        let mut reader = EpisodeReader::new(BufReader::new(file))?;
        let header = reader.header().clone();
        assert_eq!(header.scene.seed, *seed, "{name}");
        let delay = header
            .conditions
            .as_ref()
            .and_then(|c| c.get("control_delay_steps"));
        assert!(
            matches!(delay, Some(ConditionValue::Number(d)) if (0.0..=2.0).contains(d)),
            "{delay:?}"
        );
        assert_ne!(header.body, base, "the body is randomised");
        assert_eq!(header.body.parts.len(), base.parts.len());
        let count = reader.by_ref().collect::<Result<Vec<_>, _>>()?.len();
        let end = reader.end().ok_or("no end record")?;
        assert_eq!(usize::try_from(end.steps)?, count);
        assert!(end.steps >= 1 && end.steps <= 120, "{}", end.steps);
        steps += end.steps;
    }
    // The recordings load and replay.
    let first = record.join(&names[0]);
    let rrd = temp.path().join("x.rrd");
    let replayed = Command::new(env!("CARGO_BIN_EXE_motion"))
        .current_dir(root())
        .arg("replay")
        .arg(&first)
        .arg("--save")
        .arg(&rrd)
        .output()?;
    let stderr = String::from_utf8_lossy(&replayed.stderr);
    assert_eq!(replayed.status.code(), Some(0), "{stderr}");
    assert!(fs::metadata(&rrd)?.len() > 0, "the rrd is empty");
    let mean = value(&results, "mean_seconds_standing").value;
    assert!(
        (mean * 60.0 * 4.0 - f64::from(steps)).abs() < 1e-6,
        "{mean} {steps}"
    );
    Ok(())
}

// AC: MP-09.3
#[test]
fn episodes_that_survive_end_as_finished() -> TestResult {
    let (temp, run) = copy()?;
    let out = temp.path().join("r2.json");
    let record = temp.path().join("episodes");
    let output = Command::new(env!("CARGO_BIN_EXE_motion"))
        .current_dir(root())
        .args(["eval", "standing", "--run"])
        .arg(&run)
        .args(["--episodes", "2", "--seconds", "0.1", "--out"])
        .arg(&out)
        .arg("--record")
        .arg(&record)
        .output()?;
    succeeded(&output);
    let results = load(&out)?;
    assert!((value(&results, "survived").value - 2.0).abs() < 1e-12);
    assert!(value(&results, "falls").value.abs() < 1e-12);
    assert!(value(&results, "broken").value.abs() < 1e-12);
    let mut files = 0;
    for entry in fs::read_dir(&record)? {
        let mut reader = EpisodeReader::new(BufReader::new(fs::File::open(entry?.path())?))?;
        let steps = reader.by_ref().collect::<Result<Vec<_>, _>>()?.len();
        assert_eq!(steps, 6);
        let end = reader.end().ok_or("no end record")?;
        assert_eq!(end.reason, EndReason::Finished);
        files += 1;
    }
    assert_eq!(files, 2);
    Ok(())
}

// AC: MP-09.3
#[test]
fn an_existing_out_is_kept() -> TestResult {
    let (temp, run) = copy()?;
    let out = temp.path().join("r2.json");
    fs::write(&out, b"keep\r\nthis")?;
    let output = eval(&run, &out, &[])?;
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("exists already"), "{stderr}");
    assert_eq!(fs::read(&out)?, b"keep\r\nthis");
    Ok(())
}

// AC: MP-09.3
#[test]
fn an_unknown_task_names_the_known_ones() -> TestResult {
    let temp = tempfile::tempdir()?;
    let output = Command::new(env!("CARGO_BIN_EXE_motion"))
        .current_dir(root())
        .args(["eval", "walking", "--run"])
        .arg(temp.path())
        .arg("--out")
        .arg(temp.path().join("r2.json"))
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("standing"), "{stderr}");
    Ok(())
}
