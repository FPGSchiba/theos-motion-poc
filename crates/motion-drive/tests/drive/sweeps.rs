//! A small repository for the sweep to run in: the human body, synthetic scenes, a synthetic walk
//! and a synthetic punch, all below a temporary folder with a space in its name.

use std::path::{Path, PathBuf};

use motion_drive::DriveError;
use motion_drive::sweep::{Grid, Outcome, Plan, PunchPlan, Sweep};
use motion_formats::clip::{self, Clip};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::ground::Ground;
use motion_formats::results::Measure;
use motion_formats::scene::{self, Scene, SceneClip, Shove};
use motion_sim::settings::standard;

use crate::synthetic::{WALK_FILE, human, punch, root, walk, walk_scene};

pub const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
/// The second clip of the punch scene, relative to the data folder.
pub const PUNCH_FILE: &str = "clips/punch.clip.json";

/// The files of a sweep; they go when this is dropped.
pub struct Files {
    dir: tempfile::TempDir,
}

/// Where the plan finds the scene called `name`.
pub fn scene_file(name: &str) -> String {
    format!("scenes/{name}.scene.ron")
}

impl Files {
    /// The body, the two clips and `scenes`, each in the file of its name.
    pub fn holding(scenes: &[Scene]) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("motion sweep ")
            .tempdir()
            .expect("a temporary folder");
        let body = human();
        let files = Self { dir };
        let text = std::fs::read_to_string(root().join("bodies/human.body.ron")).expect("a body");
        files.write("bodies/human.body.ron", &text);
        for (file, made) in [(WALK_FILE, walk(&body)), (PUNCH_FILE, punch(&body))] {
            let text = clip::save(&made).expect("a valid clip");
            files.write(&format!("data/{file}"), &text);
        }
        for scene in scenes {
            files.write_scene(&scene.name, scene);
        }
        files
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    pub fn data(&self) -> PathBuf {
        self.root().join("data")
    }

    /// Writes `text` to the path `file` below the root.
    pub fn write(&self, file: &str, text: &str) {
        let path = self.root().join(file);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder is made");
        std::fs::write(path, text).expect("a file is written");
    }

    /// Writes `scene` to the file the plan calls `name`.
    pub fn write_scene(&self, name: &str, scene: &Scene) {
        self.write(
            &scene_file(name),
            &scene::save(scene).expect("a valid scene"),
        );
    }

    /// Puts `clip` in the place of the synthetic punch.
    pub fn write_punch(&self, clip: &Clip) {
        let text = clip::save(clip).expect("a valid clip");
        self.write(&format!("data/{PUNCH_FILE}"), &text);
    }

    pub fn prepare(&self, plan: Plan) -> Result<Sweep, DriveError> {
        Sweep::prepare(
            plan,
            self.root(),
            &self.data(),
            standard(),
            COMMIT.to_owned(),
        )
    }
}

/// The scene of the synthetic walk with another name, seed and duration.
pub fn walking(name: &str, seed: u64, steps: u32) -> Scene {
    Scene {
        name: name.to_owned(),
        seed,
        steps,
        ..walk_scene()
    }
}

/// `scene` on ground of ±5 cm.
pub fn on_bumps(scene: Scene) -> Scene {
    Scene {
        ground: Ground::Bumpy {
            friction: 0.8,
            height: 0.05,
            cell: 0.25,
            size: 20.0,
            seed: scene.seed,
        },
        ..scene
    }
}

/// `scene` with a shove of `steps` steps on the chest from `start_step` on.
pub fn shoved(scene: Scene, start_step: u32, steps: u32) -> Scene {
    Scene {
        shoves: Some(vec![Shove {
            part: "chest".to_owned(),
            start_step,
            steps,
            force: [100.0, 0.0, 0.0],
        }]),
        ..scene
    }
}

/// The scene `punch`: the walk on flat ground with the punch over it.
pub fn punching() -> Scene {
    let scene = walking("punch", 0, 270);
    let clip = |file: &str, start_step| SceneClip {
        file: file.to_owned(),
        start_step,
        from: None,
        hold: None,
    };
    Scene {
        clips: Some(vec![clip(WALK_FILE, 0), clip(PUNCH_FILE, 120)]),
        ..scene
    }
}

/// The plan of the scenes with these names and `punch`, whose grid has the lifts `max_up_force`.
pub fn plan(grid: &[&str], other: &[&str], first_start: u32, starts: u32, lifts: &[f64]) -> Plan {
    let files = |names: &[&str]| names.iter().map(|name| scene_file(name)).collect();
    Plan {
        version: 1,
        grid_scenes: files(grid),
        other_scenes: files(other),
        punch: PunchPlan {
            scene: scene_file("punch"),
            part: "right_hand".to_owned(),
            first_start,
            starts,
        },
        grid: Grid {
            hip_height: vec![0.95],
            stiffness: vec![10000.0],
            damping_per_stiffness: 0.1,
            max_up_force: lifts.to_vec(),
            max_side_force: vec![400.0],
            max_upright_torque: vec![400.0],
        },
    }
}

/// The scenes of [`small`].
pub fn scenes() -> Vec<Scene> {
    vec![
        walking("flat", 5, 120),
        on_bumps(walking("bumps", 3, 120)),
        shoved(walking("shoves", 5, 60), 20, 6),
        punching(),
    ]
}

/// 2 settings, 2 grid scenes of 2 s, 1 other scene and 3 starts.
pub fn small() -> Plan {
    plan(&["flat", "bumps"], &["shoves"], 60, 3, &[0.0, 700.0])
}

/// `plan` with a helper that does nothing in its two settings.
pub fn without_help(plan: Plan) -> Plan {
    Plan {
        grid: Grid {
            hip_height: vec![0.9, 0.95],
            max_up_force: vec![0.0],
            max_side_force: vec![0.0],
            max_upright_torque: vec![0.0],
            ..plan.grid
        },
        ..plan
    }
}

/// The text of `name` in `conditions`, if it is one.
pub fn text<'a>(conditions: Option<&'a Conditions>, name: &str) -> Option<&'a str> {
    match conditions?.get(name)? {
        ConditionValue::Text(text) => Some(text),
        ConditionValue::Number(_) => None,
    }
}

/// The values of the scene `scene`, in the order of the results.
pub fn of_scene(outcome: &Outcome, scene: &str) -> Vec<Measure> {
    let is_of = |m: &&Measure| text(m.conditions.as_ref(), "scene") == Some(scene);
    outcome.values.iter().filter(is_of).cloned().collect()
}

/// The value called `name`, of the right hand where it is of a part.
pub fn value(values: &[Measure], name: &str) -> Option<f64> {
    let is_wanted = |m: &&Measure| {
        m.name == name
            && text(m.conditions.as_ref(), "part").is_none_or(|part| part == "right_hand")
    };
    values.iter().find(is_wanted).map(|m| m.value)
}
