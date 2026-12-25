//! How the views are laid out: the episodes next to each other, the plot below (§6.5).

use rerun::blueprint::{
    Blueprint, BlueprintActivation, ContainerLike, Horizontal, Spatial3DView, TimePanel,
    TimeSeriesView, Vertical,
};
use rerun::external::re_sdk_types::blueprint::archetypes::EyeControls3D;
use rerun::log::{LogMsg, PendingRow};
use rerun::{
    AsComponents, EntityPath, RecordingStream, RecordingStreamBuilder, RecordingStreamResult,
    StoreId, TimeCell, TimePoint,
};

use crate::rerun_recorder::{FOLLOW, PLOTS, Side, TIME};

/// What the camera of a 3D view looks at, in m from the origin of the view: the middle of a body.
pub const LOOK_TARGET: [f32; 3] = [0.0, 0.9, 0.0];
/// Where the camera of a 3D view is, in m from the origin of the view: in front of a body that faces
/// +Z, a little to its side and above it.
pub const CAMERA_POSITION: [f32; 3] = [2.6, 1.7, 3.2];

/// The heights of the 3D views and of the plot, relative to each other.
const ROW_SHARES: [f32; 2] = [4.0, 1.0];
/// The timeline on which rerun keeps the rows of a layout.
const LAYOUT_TIME: &str = "blueprint";
/// The entity, below a 3D view, that holds its camera.
const CAMERA: &str = "EyeControls3D";

/// Sends the layout for episodes shown side by side, each with the name of its view.
///
/// Every episode has a 3D view that follows its own body; the helper shares are in one plot below.
/// It becomes the active layout of the application and its default. The default alone is not enough:
/// a viewer that has shown another recording keeps the active layout of that one. With `RERUN=off`
/// in the environment rerun cannot make a layout: then there is only a warning.
///
/// # Errors
/// When rerun cannot start the streams in which the layout is made.
pub fn send_layout(
    stream: &RecordingStream,
    names: &[(Side, String)],
) -> RecordingStreamResult<()> {
    // rerun makes the layout in a stream of its own, which `RERUN=off` does switch off, and panics.
    if !rerun::decide_logging_enabled(true) {
        tracing::warn!("RERUN is off in the environment: the recording has no layout of its views");
        return Ok(());
    }
    let Some(info) = stream.store_info() else {
        // The stream is disabled and drops everything.
        return Ok(());
    };
    let (blueprint, views) = blueprint(names);
    // The views of the SDK cannot hold a camera. So the layout goes to memory first, where the
    // cameras are added before the message that activates it, the last one.
    let (memory, storage) = RecordingStreamBuilder::new(info.application_id().clone())
        .enabled(true)
        .memory()?;
    let activation = BlueprintActivation {
        make_active: true,
        make_default: true,
    };
    blueprint.send(&memory, activation)?;
    let mut messages = Vec::new();
    for message in storage.take() {
        if let LogMsg::BlueprintActivationCommand(command) = message {
            messages.extend(cameras(&command.blueprint_id, &views)?);
            stream.send_blueprint(std::mem::take(&mut messages), command);
        } else if message.store_id().is_blueprint() {
            messages.push(message);
        }
    }
    Ok(())
}

/// The views in their containers, and the paths of the 3D views in the layout.
fn blueprint(names: &[(Side, String)]) -> (Blueprint, Vec<EntityPath>) {
    let views: Vec<_> = names.iter().map(|(side, name)| view(*side, name)).collect();
    let paths = views
        .iter()
        .filter_map(|view| match view {
            ContainerLike::View(view) => Some(view.blueprint_path()),
            _ => None,
        })
        .collect();
    let plots = [Side::A, Side::B].map(|side| format!("/{}/{PLOTS}/**", side.root()));
    let plot = TimeSeriesView::new("Helper share").with_contents(plots);
    let rows = [Horizontal::new(views).into(), plot.into()];
    let blueprint = Blueprint::new(Vertical::new(rows).with_row_shares(ROW_SHARES))
        .with_time_panel(TimePanel::new().with_timeline(TIME));
    (blueprint, paths)
}

/// The 3D view of an episode. Its origin moves with the body.
fn view(side: Side, name: &str) -> ContainerLike {
    let root = side.root();
    Spatial3DView::new(format!("{}: {name}", side.label()))
        .with_origin(format!("/{root}/{FOLLOW}"))
        .with_contents([format!("/{root}/**")])
        .into()
}

/// The messages that give every view its camera, in the layout `store`.
///
/// The camera stands still relative to the origin of its view, so it moves with the body. rerun's
/// own camera would look at the middle of the whole scene instead.
fn cameras(store: &StoreId, views: &[EntityPath]) -> RecordingStreamResult<Vec<LogMsg>> {
    let (stream, storage) = RecordingStreamBuilder::from_store_id(store)
        .enabled(true)
        .memory()?;
    let time = TimePoint::STATIC.with_index(LAYOUT_TIME, TimeCell::from_sequence(0));
    let camera = EyeControls3D::new()
        .with_position(CAMERA_POSITION)
        .with_look_target(LOOK_TARGET);
    for view in views {
        let row = PendingRow::from_iter(time.clone(), camera.as_serialized_batches());
        stream.record_row(view.join(&CAMERA.into()), row, false);
    }
    // The layout has introduced its store already.
    let mut messages = storage.take();
    messages.retain(|message| matches!(message, LogMsg::ArrowMsg(..)));
    Ok(messages)
}
