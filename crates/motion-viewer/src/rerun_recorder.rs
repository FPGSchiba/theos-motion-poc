//! The rerun recorder: writes the pictures of an episode to a rerun stream (§6.1, §6.2).
//!
//! It only translates; the maths is in [`crate::picture`].

use std::time::Duration;

use motion_formats::body::Body;
use motion_formats::episode::{EndReason, Header, Step};
use motion_record::{RecordError, Recorder};
use rerun::components::AlbedoFactor;
use rerun::log::PendingRow;
use rerun::{
    Arrows3D, AsComponents, Clear, Color, EntityPath, EntityPathPart, Mesh3D, Points3D, Quaternion,
    RecordingStream, Scalars, SerializedComponentBatch, TextLog, TextLogLevel, TimeCell, TimePoint,
    Transform3D, ViewCoordinates,
};

use crate::error::ViewerError;
use crate::picture::{Arrow, Painter, Picture, Pose, Tile};
use crate::shapes;

/// The timeline of the simulated time.
pub(crate) const TIME: &str = "time";
/// The timeline of the step numbers.
const STEP: &str = "step";
/// The entity, below the root, that moves with the pelvis: the origin of the 3D view.
pub(crate) const FOLLOW: &str = "follow";
/// The entity, below the root, that holds the plots.
pub(crate) const PLOTS: &str = "plots";

/// How long the end of a recording waits until everything is written.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(10);

const HELPER_RADIUS: f32 = 0.015;
const CONTACT_ARROW_RADIUS: f32 = 0.01;
const CONTACT_POINT_RADIUS: f32 = 0.02;
const GROUND_ALBEDO: [u8; 3] = [120, 120, 110];

fn body_color() -> Color {
    Color::from_rgb(90, 150, 230)
}

fn ghost_color() -> Color {
    Color::from_unmultiplied_rgba(255, 170, 40, 70)
}

fn helper_color() -> Color {
    Color::from_rgb(230, 40, 40)
}

fn contact_color() -> Color {
    Color::from_rgb(40, 200, 80)
}

/// Which of the episodes shown side by side a recorder writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// The first episode, below `/a`.
    A,
    /// The second episode, below `/b`.
    B,
}

impl Side {
    /// The name of the root entity.
    pub(crate) fn root(self) -> &'static str {
        match self {
            Side::A => "a",
            Side::B => "b",
        }
    }

    /// The letter in the name of the view.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Side::A => "A",
            Side::B => "B",
        }
    }
}

/// Shows one episode in rerun, below the root entity of its [`Side`].
///
/// rerun hides most of its errors, so a viewer or file that failed is noticed only at the end, by
/// [`finish`](Recorder::finish) or [`finish_cut_off`](Self::finish_cut_off). The stream must be
/// built with `enabled(true)`; otherwise the environment variable `RERUN=off` drops everything.
///
/// Do not record a running episode into a stream made with rerun's own `.save()`: when the disk is
/// full, closing that stream can hang forever. Write it with `motion_record::FileRecorder` and
/// replay the file with [`write_rrd`](crate::replay::write_rrd).
#[derive(Debug)]
pub struct RerunRecorder {
    painter: Painter,
    canvas: Canvas,
    steps: u64,
    dead: bool,
}

impl RerunRecorder {
    /// A recorder for the episode of `header`; it shows the start at once.
    ///
    /// # Errors
    /// [`RecordError::Viewer`] with a [`ViewerError`] when the header breaks a rule.
    pub fn new(stream: RecordingStream, side: Side, header: &Header) -> Result<Self, RecordError> {
        let mut painter = Painter::new(header).map_err(viewer)?;
        let mut canvas = Canvas::new(stream, side, &header.body);
        canvas.draw(&painter.start());
        Ok(Self {
            painter,
            canvas,
            steps: 0,
            dead: false,
        })
    }

    /// Ends an episode whose record stops without an end, and says so in the text log.
    ///
    /// # Errors
    /// [`RecordError::Viewer`] with [`ViewerError::Flush`] when not everything was written, and
    /// [`RecordError::Dead`] when an earlier call failed.
    pub fn finish_cut_off(self) -> Result<(), RecordError> {
        let text = format!(
            "cut off after {} steps: the recording is incomplete",
            self.steps
        );
        self.end(&text, TextLogLevel::WARN)
    }

    fn end(self, text: &str, level: &str) -> Result<(), RecordError> {
        if self.dead {
            return Err(RecordError::Dead);
        }
        self.canvas.log(text, level);
        self.canvas.flush().map_err(viewer)
    }
}

impl Recorder for RerunRecorder {
    fn step(&mut self, step: &Step) -> Result<(), RecordError> {
        if self.dead {
            return Err(RecordError::Dead);
        }
        match self.painter.step(step) {
            Ok(picture) => {
                self.canvas.draw(&picture);
                self.steps += 1;
                Ok(())
            }
            Err(error) => {
                self.dead = true;
                Err(viewer(error))
            }
        }
    }

    fn finish(self: Box<Self>, reason: EndReason) -> Result<(), RecordError> {
        let reason = match reason {
            EndReason::Finished => "finished",
            EndReason::Fell => "fell",
            EndReason::Stopped => "stopped",
        };
        let text = format!("ended: {reason} after {} steps", self.steps);
        self.end(&text, TextLogLevel::INFO)
    }
}

fn viewer(error: ViewerError) -> RecordError {
    RecordError::Viewer(Box::new(error))
}

/// The entities of one episode, and the time of the last picture.
#[derive(Debug)]
struct Canvas {
    rows: Rows,
    root: EntityPath,
    now: TimePoint,
    body: Vec<Part>,
    ghost: Vec<Part>,
    helper: Entity,
    contacts: Entity,
    helper_share: Entity,
}

impl Canvas {
    /// The canvas with what never changes: which way is up.
    fn new(stream: RecordingStream, side: Side, body: &Body) -> Self {
        let root = EntityPath::from(vec![EntityPathPart::new(side.root())]);
        let rows = Rows(stream);
        rows.row(
            &root,
            &TimePoint::STATIC,
            &ViewCoordinates::RIGHT_HAND_Y_UP(),
        );
        let parts = |group: &str, color: Color| {
            let group = child(&root, group);
            body.parts
                .iter()
                .map(|part| Part {
                    entity: Entity::new(child(&group, &part.name)),
                    shape: shapes::solid(&part.shape, color),
                })
                .collect()
        };
        Self {
            now: TimePoint::STATIC,
            body: parts("body", body_color()),
            ghost: parts("ghost", ghost_color()),
            helper: Entity::new(child(&root, "helper")),
            contacts: Entity::new(child(&root, "contacts")),
            helper_share: Entity::new(child(&child(&root, PLOTS), "helper_share")),
            rows,
            root,
        }
    }

    fn draw(&mut self, picture: &Picture) {
        self.now = time_point(picture);
        let (rows, now) = (&self.rows, &self.now);
        for tile in &picture.tiles {
            let name = format!("{}_{}", tile.id.x, tile.id.z);
            let path = child(&child(&self.root, "ground"), &name);
            rows.row(&path, &TimePoint::STATIC, &mesh(tile));
        }
        // Without a pelvis the view stays where it is.
        if let Some(point) = picture.follow {
            let path = child(&self.root, FOLLOW);
            rows.row(&path, now, &Transform3D::from_translation(point));
        }
        for (part, pose) in self.body.iter_mut().zip(&picture.body) {
            part.draw(rows, now, *pose);
        }
        for (part, pose) in self.ghost.iter_mut().zip(&picture.ghost) {
            part.draw(rows, now, *pose);
        }
        let helper = picture
            .helper
            .map(|arrow| arrows(&[arrow], helper_color(), HELPER_RADIUS));
        self.helper.draw(rows, now, helper.as_ref());
        let contacts = contacts(&picture.contacts);
        self.contacts.draw(rows, now, contacts.as_ref());
        let share = picture.helper_share.map(Scalars::single);
        self.helper_share.draw(rows, now, share.as_ref());
        for note in &picture.notes {
            self.log(note, TextLogLevel::WARN);
        }
    }

    /// Writes a line to the text log, at the time of the last picture.
    fn log(&self, text: &str, level: &str) {
        let line = TextLog::new(text).with_level(level);
        self.rows.row(&child(&self.root, "log"), &self.now, &line);
    }

    fn flush(&self) -> Result<(), ViewerError> {
        Ok(self.rows.0.flush_with_timeout(FLUSH_TIMEOUT)?)
    }
}

/// The only way into the stream.
#[derive(Debug)]
struct Rows(RecordingStream);

impl Rows {
    /// Writes one row at an explicit time. `log` and `set_time_*` of rerun keep the time per
    /// thread, and a recorder may move between threads.
    fn row(&self, path: &EntityPath, time: &TimePoint, components: &impl AsComponents) {
        let row = PendingRow::from_iter(time.clone(), components.as_serialized_batches());
        self.0.record_row(path.clone(), row, false);
    }
}

/// An entity that comes and goes.
#[derive(Debug)]
struct Entity {
    path: EntityPath,
    shown: bool,
}

impl Entity {
    fn new(path: EntityPath) -> Self {
        Self { path, shown: false }
    }

    /// Shows `components`, or clears the entity once when there are none.
    fn draw(&mut self, rows: &Rows, time: &TimePoint, components: Option<&impl AsComponents>) {
        if let Some(components) = components {
            rows.row(&self.path, time, components);
        } else if self.shown {
            rows.row(&self.path, time, &Clear::flat());
        }
        self.shown = components.is_some();
    }
}

/// A part of the body or of the ghost.
#[derive(Debug)]
struct Part {
    entity: Entity,
    shape: Vec<SerializedComponentBatch>,
}

impl Part {
    /// Moves the part. Its shape comes along whenever the part appears, as temporal data: `Clear`
    /// does not hide a static shape, which would jump to the origin instead.
    fn draw(&mut self, rows: &Rows, time: &TimePoint, pose: Option<Pose>) {
        let components = pose.map(|pose| {
            let rotation = Quaternion::from_xyzw(pose.rotation);
            let mut components = Transform3D::from_translation_rotation(pose.position, rotation)
                .as_serialized_batches();
            if !self.entity.shown {
                components.extend_from_slice(&self.shape);
            }
            components
        });
        self.entity.draw(rows, time, components.as_ref());
    }
}

/// The entity `name` below `parent`. The name is taken as it is: a `/` in it starts no new level.
fn child(parent: &EntityPath, name: &str) -> EntityPath {
    parent / EntityPathPart::new(name)
}

fn time_point(picture: &Picture) -> TimePoint {
    TimePoint::STATIC
        .with_index(TIME, rerun::time::Duration::from_secs(picture.seconds))
        .with_index(STEP, TimeCell::from_sequence(picture.step))
}

fn arrows(arrows: &[Arrow], color: Color, radius: f32) -> Arrows3D {
    Arrows3D::from_vectors(arrows.iter().map(|arrow| arrow.vector))
        .with_origins(arrows.iter().map(|arrow| arrow.origin))
        .with_colors([color])
        .with_radii([radius])
}

/// A point and an arrow for every contact; none without contacts.
fn contacts(contacts: &[Arrow]) -> Option<Vec<SerializedComponentBatch>> {
    if contacts.is_empty() {
        return None;
    }
    let points = Points3D::new(contacts.iter().map(|contact| contact.origin))
        .with_colors([contact_color()])
        .with_radii([CONTACT_POINT_RADIUS]);
    let mut components = points.as_serialized_batches();
    let arrows = arrows(contacts, contact_color(), CONTACT_ARROW_RADIUS);
    components.extend(arrows.as_serialized_batches());
    Some(components)
}

fn mesh(tile: &Tile) -> Mesh3D {
    Mesh3D::new(tile.positions.iter().copied())
        .with_triangle_indices(tile.triangles.iter().copied())
        .with_vertex_normals(tile.normals.iter().copied())
        .with_albedo_factor(AlbedoFactor::from(GROUND_ALBEDO))
}
