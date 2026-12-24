//! Writes two synthetic episodes to look at with `motion replay`:
//!
//! ```text
//! cargo run -p motion-viewer --example synthetic_episodes -- <FOLDER> [SECONDS]
//! ```
//!
//! Nothing here is simulated. The example doll of the contracts glides in a circle over the bumpy
//! ground of the example scene, its joints reach 60 % of their targets, a helper carries a part of
//! its weight and the ground the rest. In `broken.episode.msgpack` the arm is NaN from second 5 to
//! second 10; `whole.episode.msgpack` is the same without that. They last 30 s, or `SECONDS`. Files
//! that exist are not overwritten.

use std::error::Error;
use std::f32::consts::TAU;
use std::fs::File;
use std::io::BufReader;
use std::ops::Range;
use std::path::{Path, PathBuf};

use motion_formats::angles::rotation_from_angles;
use motion_formats::episode::{
    Contact, ContactOther, EndReason, EpisodeReader, Header, HelperWrench, PartState, Step, Target,
};
use motion_formats::ground::{Ground, HeightGrid, heights};
use motion_formats::kinematics::part_poses;
use motion_record::{FileRecorder, Recorder};

const SECONDS: u16 = 30;
const STEPS_PER_SECOND: u16 = 60;
/// The circle of the pelvis around the origin, in m, and the time for one round, in s.
const RADIUS: f32 = 1.5;
const ROUND: f32 = 15.0;
/// Half the height of the pelvis of the doll, in m.
const PELVIS_HALF_HEIGHT: f32 = 0.1;
/// How much of its target a joint reaches.
const REACHED: f32 = 0.6;
/// The part that breaks, and when, in s.
const BROKEN_PART: &str = "arm";
const BROKEN: Range<f32> = 5.0..10.0;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let folder = PathBuf::from(args.next().ok_or("which folder?")?);
    let seconds = match args.next() {
        Some(text) => text.to_string_lossy().parse()?,
        None => SECONDS,
    };
    let steps = seconds
        .checked_mul(STEPS_PER_SECOND)
        .ok_or("too many seconds")?;
    let doll = Doll::new()?;
    doll.record(&folder.join("whole.episode.msgpack"), steps, false)?;
    doll.record(&folder.join("broken.episode.msgpack"), steps, true)
}

/// The example doll on its ground.
struct Doll {
    header: Header,
    /// The weight, in N.
    weight: f32,
    /// The height of the pelvis: its bottom is as high as the highest bump can be.
    pelvis_height: f32,
    cell: f32,
    ground: Vec<[f32; 3]>,
}

impl Doll {
    fn new() -> Result<Self, Box<dyn Error>> {
        let mut header = example_header()?;
        if header.physics.steps_per_second != u32::from(STEPS_PER_SECOND) {
            return Err("the example episode has another time step".into());
        }
        "synthetic-circle".clone_into(&mut header.controller);
        header.conditions = None;
        let Ground::Bumpy { height, .. } = header.scene.ground else {
            return Err("the ground of the example episode is not bumpy".into());
        };
        let grid = heights(&header.scene.ground)?.ok_or("a bumpy ground has heights")?;
        let mass: f32 = header.body.parts.iter().map(|part| part.mass).sum();
        let mut doll = Self {
            weight: mass * header.physics.gravity[1].abs(),
            pelvis_height: height + PELVIS_HALF_HEIGHT,
            cell: grid.cell,
            ground: ground_points(&grid)?,
            header,
        };
        doll.header.start = doll.parts(0.0, &doll.targets(0.0))?;
        Ok(doll)
    }

    fn record(&self, path: &Path, steps: u16, broken: bool) -> Result<(), Box<dyn Error>> {
        let mut recorder = FileRecorder::create(path, &self.header)?;
        for number in 0..steps {
            // The state of a step is the one at its end.
            let time = (f32::from(number) + 1.0) / f32::from(STEPS_PER_SECOND);
            let mut step = self.step(number, time)?;
            if broken && BROKEN.contains(&time) {
                let part = self.header.body.part_index(BROKEN_PART);
                step.parts[part.ok_or("no part to break")?] = PartState {
                    position: [f32::NAN; 3],
                    rotation: [f32::NAN; 4],
                    velocity: [f32::NAN; 3],
                    angular_velocity: [f32::NAN; 3],
                };
            }
            recorder.step(&step)?;
        }
        Ok(Box::new(recorder).finish(EndReason::Finished)?)
    }

    fn step(&self, number: u16, time: f32) -> Result<Step, Box<dyn Error>> {
        let targets = self.targets(time);
        // Between 20 % and 60 % of the weight, and a little to the side.
        let share = 0.4 + 0.2 * (TAU * time / 5.0).sin();
        let side = 0.1 * (TAU * time / 3.0).sin();
        Ok(Step {
            step: u32::from(number),
            parts: self.parts(time, &targets)?,
            targets: targets
                .into_iter()
                .map(|angle| Target {
                    angle,
                    velocity: 0.0,
                })
                .collect(),
            helper: HelperWrench {
                force: [side * self.weight, share * self.weight, 0.0],
                torque: [0.0; 3],
            },
            contacts: self.contacts(time, (1.0 - share) * self.weight),
            rewards: vec![0.0; self.header.rewards.len()],
        })
    }

    /// Where the pelvis is: on the circle, turned along its path.
    fn pelvis(&self, time: f32) -> ([f32; 3], [f32; 4]) {
        let turn = TAU * time / ROUND;
        let position = [
            RADIUS * turn.cos(),
            self.pelvis_height,
            -RADIUS * turn.sin(),
        ];
        (position, [0.0, (turn / 2.0).sin(), 0.0, (turn / 2.0).cos()])
    }

    /// One target per axis: a slow swing to 80 % of the limits, every axis at its own pace.
    fn targets(&self, time: f32) -> Vec<f32> {
        let axes = self.header.body.joints.iter().flat_map(|joint| &joint.axes);
        axes.zip(1_u8..)
            .map(|(axis, number)| {
                0.8 * axis.limits.max * (time * (0.7 + 0.1 * f32::from(number))).sin()
            })
            .collect()
    }

    /// The parts with every joint at [`REACHED`] of its target. No velocities: nothing shows them.
    fn parts(&self, time: f32, targets: &[f32]) -> Result<Vec<PartState>, Box<dyn Error>> {
        let body = &self.header.body;
        let mut reached = targets.iter().map(|target| REACHED * target);
        let rotations: Vec<_> = body
            .joints
            .iter()
            .map(|joint| {
                let angles: Vec<f32> = reached.by_ref().take(joint.axes.len()).collect();
                rotation_from_angles(&angles, joint)
            })
            .collect();
        let (position, rotation) = self.pelvis(time);
        let poses = part_poses(body, position, rotation, &rotations)?;
        Ok(poses
            .into_iter()
            .map(|pose| PartState {
                position: pose.position,
                rotation: pose.rotation,
                velocity: [0.0; 3],
                angular_velocity: [0.0; 3],
            })
            .collect())
    }

    /// The corners of the ground's cell below the pelvis carry `force`, in N, in equal shares.
    fn contacts(&self, time: f32, force: f32) -> Vec<Contact> {
        let ([x, _, z], _) = self.pelvis(time);
        let near = |p: &&[f32; 3]| (p[0] - x).abs() < self.cell && (p[2] - z).abs() < self.cell;
        self.ground
            .iter()
            .filter(near)
            .map(|&point| Contact {
                part: 0,
                other: ContactOther::Ground,
                point,
                normal: [0.0, 1.0, 0.0],
                impulse: force / 4.0 / f32::from(STEPS_PER_SECOND),
            })
            .collect()
    }
}

/// The header of the example episode of the contracts.
fn example_header() -> Result<Header, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/contracts/examples/fall.episode.msgpack");
    let reader = EpisodeReader::new(BufReader::new(File::open(path)?))?;
    Ok(reader.header().clone())
}

/// The points of the height grid in the world.
fn ground_points(grid: &HeightGrid) -> Result<Vec<[f32; 3]>, Box<dyn Error>> {
    let half = f32::from(u16::try_from(grid.cells)?) * grid.cell / 2.0;
    let mut points = Vec::new();
    for z in 0..=grid.cells {
        for x in 0..=grid.cells {
            let height = grid.at(x, z).ok_or("a point outside the grid")?;
            let [px, pz] = [u16::try_from(x)?, u16::try_from(z)?]
                .map(|index| f32::from(index) * grid.cell - half);
            points.push([px, height, pz]);
        }
    }
    Ok(points)
}
