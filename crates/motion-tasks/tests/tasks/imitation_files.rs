//! The files of an imitation run: the body and the clip, held to their hashes. The clip is the
//! synthetic walk; no motion data is needed.

use motion_drive::clips::sha256_hex;
use motion_tasks::TaskError;
use motion_tasks::imitation::files::Files;
use motion_tasks::imitation::settings::Settings;

use crate::synthetic::{Data, WALK_FILE, human, walk};

const CONFIG: &str = include_str!("../../../../configs/imitation.toml");
const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");

/// A folder with the body file (with `text`) and a data folder with the synthetic walk, and the
/// settings that name them.
struct Setup {
    root: tempfile::TempDir,
    data: Data,
    settings: Settings,
}

fn setup(body_text: &str) -> Setup {
    let root = tempfile::tempdir().expect("a folder");
    let bodies = root.path().join("bodies");
    std::fs::create_dir_all(&bodies).expect("a folder");
    std::fs::write(bodies.join("human.body.ron"), body_text).expect("the body");
    let data = Data::holding(&[(WALK_FILE, &walk(&human()))]);
    let bytes = std::fs::read(data.path().join(WALK_FILE)).expect("the clip");
    let mut settings = Settings::from_training_config(CONFIG).expect("the config");
    settings.clip_sha256 = sha256_hex(&bytes);
    settings.data = data.path().to_string_lossy().into_owned();
    Setup {
        root,
        data,
        settings,
    }
}

fn load(setup: &Setup) -> Files {
    Files::load(&setup.settings, setup.root.path()).expect("both files load")
}

fn refusal(setup: &Setup) -> TaskError {
    Files::load(&setup.settings, setup.root.path()).expect_err("refused")
}

// AC: MP-10.1
#[test]
fn the_body_and_the_clip_load() {
    let setup = setup(HUMAN);
    let files = load(&setup);
    assert_eq!(files.clip.sha256, setup.settings.clip_sha256);
    assert_eq!(files.body.name, human().name);
    assert!(setup.data.path().to_string_lossy().contains(' '));
}

// AC: MP-10.1
#[test]
fn a_body_with_crlf_line_ends_loads() {
    let crlf = HUMAN.replace("\r\n", "\n").replace('\n', "\r\n");
    assert_ne!(crlf, HUMAN.replace("\r\n", "\n"));
    load(&setup(&crlf));
}

// AC: MP-10.1
#[test]
fn an_edited_body_is_refused_with_both_hashes() {
    let edited = HUMAN.replacen("mass: 7.8,", "mass: 7.9,", 1);
    assert_ne!(edited, HUMAN);
    let setup = setup(&edited);
    let error = refusal(&setup);
    let message = error.to_string();
    assert!(matches!(error, TaskError::BodyChanged { .. }), "{message}");
    assert!(message.contains(&setup.settings.body_sha256), "{message}");
    let lf = edited.replace("\r\n", "\n");
    assert!(message.contains(&sha256_hex(lf.as_bytes())), "{message}");
}

// AC: MP-10.1
#[test]
fn a_changed_clip_is_refused_with_both_hashes() {
    let mut setup = setup(HUMAN);
    let real = setup.settings.clip_sha256.clone();
    setup.settings.clip_sha256 = "0".repeat(64);
    let error = refusal(&setup);
    let message = error.to_string();
    let TaskError::ClipChanged { path, .. } = &error else {
        panic!("not a changed clip: {message}");
    };
    assert!(path.ends_with("walk.clip.json"), "{}", path.display());
    assert!(message.contains(&path.display().to_string()), "{message}");
    assert!(message.contains("in `clip_sha256`"), "{message}");
    assert!(message.contains(&real), "{message}");
    assert!(message.contains(&"0".repeat(64)), "{message}");
}

// AC: MP-10.1
#[test]
fn a_missing_clip_names_its_path() {
    let mut setup = setup(HUMAN);
    setup.settings.clip = "clips/nowhere.clip.json".to_owned();
    let message = refusal(&setup).to_string();
    assert!(message.contains("nowhere.clip.json"), "{message}");
}
