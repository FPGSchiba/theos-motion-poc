//! The points: the episodes with one scene and equal conditions, which of them fit together, and
//! the values they give.

use std::collections::BTreeSet;
use std::iter;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{Header, PartState};
use motion_formats::results::Measure;

use crate::error::MeasureError;
use crate::totals::{PART, Totals};

/// The conditions a value gets from its scene and its episodes.
const SCENE: &str = "scene";
const CONTROLLER: &str = "controller";
const EPISODE_COMMIT: &str = "episode_commit";

/// The names the conditions of an episode must leave free.
pub(super) const RESERVED: [&str; 4] = [SCENE, CONTROLLER, PART, EPISODE_COMMIT];

/// What is kept of a measured episode.
#[derive(Debug)]
pub(super) struct Run {
    /// The name of the episode file.
    pub file: String,
    pub header: Header,
}

#[derive(Debug)]
struct Point {
    /// The place of the scene in the list of scenes.
    scene: usize,
    first: Run,
    others: Vec<Run>,
    totals: Totals,
}

/// The points in the order of their first episodes.
#[derive(Debug, Default)]
pub(super) struct Points(Vec<Point>);

impl Points {
    /// Checks that an episode of the scene at `scene` fits the runs that are here: its physics and
    /// commit those of all, the rest those of its point.
    pub fn check(&self, scene: usize, file: &str, header: &Header) -> Result<(), MeasureError> {
        if let Some(first) = self.first_run() {
            first.check_world(file, header)?;
        }
        match self.0.iter().find(|point| point.holds(scene, header)) {
            Some(point) => point.check(file, header),
            None => Ok(()),
        }
    }

    /// These points and an episode of the scene at `scene`, which passed [`check`](Self::check).
    pub fn with(self, scene: usize, run: Run, totals: Totals) -> Self {
        let mut points = self.0;
        match points.iter().position(|p| p.holds(scene, &run.header)) {
            Some(place) => {
                let point = points.remove(place);
                points.insert(place, point.with(run, totals));
            }
            None => points.push(Point {
                scene,
                first: run,
                others: Vec::new(),
                totals,
            }),
        }
        Self(points)
    }

    pub fn first_run(&self) -> Option<&Run> {
        self.0.first().map(|point| &point.first)
    }

    pub fn has_scene(&self, scene: usize) -> bool {
        self.0.iter().any(|point| point.scene == scene)
    }

    /// The seeds of all episodes, sorted, each once.
    pub fn seeds(&self) -> Vec<u64> {
        let runs = self.0.iter().flat_map(Point::runs);
        let seeds: BTreeSet<u64> = runs.map(|run| run.header.scene.seed).collect();
        seeds.into_iter().collect()
    }

    /// The values of every point, in the order of the scenes and then of the first episodes.
    /// `commit` is that of the measuring program.
    pub fn values(&self, commit: &str) -> Result<Vec<Measure>, MeasureError> {
        let mut points: Vec<&Point> = self.0.iter().collect();
        // The sort is stable, so the points of one scene stay in the order of their episodes.
        points.sort_by_key(|point| point.scene);
        let mut values = Vec::new();
        for point in points {
            values.extend(point.values(commit)?);
        }
        Ok(values)
    }
}

impl Run {
    /// Checks that the episode `file` ran with the physics settings and the commit of this one.
    fn check_world(&self, file: &str, header: &Header) -> Result<(), MeasureError> {
        let keys = self.header.physics.differences(&header.physics);
        if !keys.is_empty() {
            return Err(MeasureError::PhysicsDiffer {
                first: self.file.clone(),
                second: file.to_owned(),
                keys,
            });
        }
        if self.header.commit != header.commit {
            return Err(MeasureError::CommitsDiffer {
                first: self.file.clone(),
                first_commit: self.header.commit.clone(),
                second: file.to_owned(),
                second_commit: header.commit.clone(),
            });
        }
        Ok(())
    }

    /// Whether `header`, which fits the point of this run, is the same header. NaN is equal to
    /// itself here, so that a run that starts broken is recognised too.
    fn is_same_run(&self, header: &Header) -> bool {
        let mine = &self.header;
        mine.scene.seed == header.scene.seed
            && mine.rewards == header.rewards
            && mine
                .start
                .iter()
                .map(bits)
                .eq(header.start.iter().map(bits))
    }
}

impl Point {
    /// Whether an episode of the scene at `scene` with `header` belongs here.
    fn holds(&self, scene: usize, header: &Header) -> bool {
        self.scene == scene && conditions(&self.first.header) == conditions(header)
    }

    fn runs(&self) -> impl Iterator<Item = &Run> {
        iter::once(&self.first).chain(&self.others)
    }

    /// Checks that the episode `file` ran the same thing as this point, and that it is not here
    /// yet. That its scene is the one of the scene file, apart from seed and helper, is known.
    fn check(&self, file: &str, header: &Header) -> Result<(), MeasureError> {
        let first = &self.first.header;
        let keys: Vec<&'static str> = [
            ("body", first.body != header.body),
            ("scene.helper", first.scene.helper != header.scene.helper),
            ("clips", first.clips != header.clips),
            ("controller", first.controller != header.controller),
        ]
        .into_iter()
        .filter_map(|(key, differs)| differs.then_some(key))
        .collect();
        if !keys.is_empty() {
            return Err(MeasureError::PointDiffers {
                first: self.first.file.clone(),
                second: file.to_owned(),
                keys,
            });
        }
        match self.runs().find(|run| run.is_same_run(header)) {
            Some(run) => Err(MeasureError::SameRun {
                first: run.file.clone(),
                second: file.to_owned(),
            }),
            None => Ok(()),
        }
    }

    fn with(self, run: Run, totals: Totals) -> Self {
        let mut others = self.others;
        others.push(run);
        Self {
            others,
            totals: self.totals + totals,
            ..self
        }
    }

    fn values(&self, commit: &str) -> Result<Vec<Measure>, MeasureError> {
        let header = &self.first.header;
        let text =
            |name: &str, value: &str| (name.to_owned(), ConditionValue::Text(value.to_owned()));
        let given = conditions(header).into_iter().flatten();
        let own = [
            text(SCENE, &header.scene.name),
            text(CONTROLLER, &header.controller),
        ];
        let other_commit = (header.commit != commit).then(|| text(EPISODE_COMMIT, &header.commit));
        let all = given
            .map(|(name, value)| (name.clone(), value.clone()))
            .chain(own)
            .chain(other_commit)
            .collect();
        self.totals
            .measures(&Conditions::new(all))
            .map_err(|error| MeasureError::Metrics {
                file: self.first.file.clone(),
                error,
            })
    }
}

/// The conditions of a header; none when they are empty, which means the same.
fn conditions(header: &Header) -> Option<&Conditions> {
    header.conditions.as_ref().filter(|c| !c.is_empty())
}

fn bits(state: &PartState) -> ([u32; 3], [u32; 4], [u32; 3], [u32; 3]) {
    (
        state.position.map(f32::to_bits),
        state.rotation.map(f32::to_bits),
        state.velocity.map(f32::to_bits),
        state.angular_velocity.map(f32::to_bits),
    )
}
