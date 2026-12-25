//! The ten fixed scenes and the two plan files in `scenes/` (§5.6 to §5.8): each is what the tables
//! of the spec say. The expected values are typed here from the tables, not read from the files.

use std::collections::BTreeSet;
use std::path::PathBuf;

use motion_drive::sweep::{Plan, Setting};
use motion_formats::body;
use motion_formats::ground::Ground;
use motion_formats::scene::{self, HelperSettings, Pose, Scene, SceneClip, Shove, Start};
use motion_formats::{FormatName, FormatVersion};

use crate::synthetic::{human, root};

fn scenes_folder() -> PathBuf {
    root().join("scenes")
}

fn read(file: &str) -> String {
    std::fs::read_to_string(scenes_folder().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

fn load(name: &str) -> Scene {
    scene::load(&read(&format!("{name}.scene.ron"))).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn clip(file: &str, start_step: u32) -> SceneClip {
    SceneClip {
        file: file.to_owned(),
        start_step,
        from: None,
    }
}

fn bumpy(seed: u64) -> Ground {
    Ground::Bumpy {
        friction: 0.8,
        height: 0.05,
        cell: 0.25,
        size: 80.0,
        seed,
    }
}

fn shoves(list: &[(u32, f32, f32)]) -> Vec<Shove> {
    {
        list.iter()
            .map(|&(start_step, x, z)| Shove {
                part: "chest".to_owned(),
                start_step,
                steps: 6,
                force: [x, 0.0, z],
            })
            .collect()
    }
}

/// What the table of §5.8 says of a scene.
fn expected(
    name: &str,
    ground: Ground,
    steps: u32,
    clips: Vec<SceneClip>,
    seed: u64,
    shoves: Option<Vec<Shove>>,
) -> Scene {
    Scene {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: name.to_owned(),
        body: "bodies/human.body.ron".to_owned(),
        ground,
        start: Start {
            position: [0.0, -25.0],
            yaw: 0.0,
            pose: Pose::Clip,
        },
        clips: Some(clips),
        shoves,
        helper: Some(HelperSettings {
            hip_height: 0.95,
            stiffness: 10000.0,
            damping: 1000.0,
            side_stiffness: 2000.0,
            side_damping: 200.0,
            upright_stiffness: 1000.0,
            upright_damping: 20.0,
            max_up_force: 500.0,
            max_side_force: 400.0,
            max_upright_torque: 400.0,
        }),
        seed,
        steps,
    }
}

fn all() -> Vec<Scene> {
    let walk = || vec![clip("clips/walk.clip.json", 0)];
    let flat = || Ground::Flat { friction: 0.8 };
    let mut scenes = vec![expected("walk-flat", flat(), 1800, walk(), 0, None)];
    for i in 1..=5 {
        let name = format!("walk-bumps-{i}");
        scenes.push(expected(&name, bumpy(i), 1800, walk(), i, None));
    }
    let lists: [&[(u32, f32, f32)]; 3] = [
        &[
            (220, -920.0, 80.0),
            (477, 200.0, -590.0),
            (852, 480.0, 720.0),
            (1041, 370.0, -830.0),
            (1449, 70.0, -200.0),
        ],
        &[
            (467, 350.0, 940.0),
            (672, -910.0, -80.0),
            (1053, -290.0, -370.0),
            (1415, 580.0, 380.0),
            (1724, -530.0, -90.0),
        ],
        &[
            (251, 490.0, -460.0),
            (613, 290.0, 670.0),
            (797, 910.0, -50.0),
            (1047, 190.0, -1030.0),
            (1478, -470.0, -390.0),
            (1703, -550.0, 500.0),
        ],
    ];
    for (i, list) in (1u64..).zip(lists) {
        let name = format!("walk-shoves-{i}");
        let seed = i + 5;
        scenes.push(expected(
            &name,
            bumpy(seed),
            1800,
            walk(),
            seed,
            Some(shoves(list)),
        ));
    }
    let punch = vec![
        clip("clips/walk.clip.json", 0),
        clip("clips/cross_right.clip.json", 120),
    ];
    scenes.push(expected("walk-punch", flat(), 270, punch, 0, None));
    scenes
}

#[test]
fn there_are_ten_scenes() {
    assert_eq!(all().len(), 10);
}

#[test]
fn every_scene_is_what_the_table_says() {
    for want in all() {
        assert_eq!(load(&want.name), want, "{}", want.name);
    }
}

#[test]
fn every_scene_fits_the_human_body() {
    let text = std::fs::read_to_string(root().join("bodies/human.body.ron")).expect("the body");
    let human_body = body::load(&text).expect("a body");
    assert_eq!(human_body.name, human().name);
    for want in all() {
        let found = load(&want.name);
        scene::check_with_body(&found, &human_body)
            .unwrap_or_else(|e| panic!("{}: {e}", want.name));
    }
}

fn plan(file: &str) -> Plan {
    Plan::parse(&read(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

#[test]
fn both_plans_name_the_same_ten_scenes() {
    let names: Vec<String> = all()
        .iter()
        .map(|s| format!("scenes/{}.scene.ron", s.name))
        .collect();
    let want: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    for file in ["r1.sweep.ron", "pgs.sweep.ron"] {
        let plan = plan(file);
        let scenes = plan.scenes();
        assert_eq!(scenes.len(), 10, "{file}");
        assert_eq!(
            scenes.iter().copied().collect::<BTreeSet<_>>(),
            want,
            "{file}"
        );
        assert_eq!(
            plan.grid_scenes,
            &names[1..6],
            "{file}: the five bumpy walks"
        );
        assert_eq!(plan.punch.scene, "scenes/walk-punch.scene.ron");
        assert_eq!(plan.punch.part, "right_hand");
        assert_eq!((plan.punch.first_start, plan.punch.starts), (60, 100));
    }
}

#[test]
fn r1_has_the_120_settings_of_the_table() {
    let plan = plan("r1.sweep.ron");
    assert_eq!(plan.grid.hip_height, [0.9, 0.95, 1.0]);
    assert_eq!(plan.grid.stiffness, [2000.0, 10000.0]);
    assert!((plan.grid.damping_per_stiffness - 0.1).abs() < 1e-12);
    assert_eq!(plan.grid.max_up_force, [300.0, 400.0, 450.0, 500.0, 700.0]);
    assert_eq!(plan.grid.max_side_force, [200.0, 400.0]);
    assert_eq!(plan.grid.max_upright_torque, [200.0, 400.0]);
    assert_eq!(plan.grid.settings().len(), 120);
}

#[test]
fn pgs_has_the_one_setting_of_the_spec() {
    let settings = plan("pgs.sweep.ron").grid.settings();
    assert_eq!(settings.len(), 1);
    let Setting {
        hip_height,
        stiffness,
        damping,
        max_up_force,
        max_side_force,
        max_upright_torque,
    } = settings[0];
    assert!((hip_height - 0.95).abs() < 1e-12);
    assert!((stiffness - 10000.0).abs() < 1e-9);
    assert!((damping - 1000.0).abs() < 1e-9);
    assert!((max_up_force - 500.0).abs() < 1e-9);
    assert!((max_side_force - 400.0).abs() < 1e-9);
    assert!((max_upright_torque - 400.0).abs() < 1e-9);
}

#[test]
fn the_scenes_folder_holds_only_these_files() {
    let mut found: Vec<String> = std::fs::read_dir(scenes_folder())
        .expect("the folder")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    found.sort();
    let mut want: Vec<String> = all()
        .iter()
        .map(|s| format!("{}.scene.ron", s.name))
        .chain(["r1.sweep.ron", "pgs.sweep.ron", "README.md"].map(str::to_owned))
        .collect();
    want.sort();
    assert_eq!(found, want);
}
