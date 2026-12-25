//! The layout of one and of two episodes, read back from the messages it sends.

use std::collections::BTreeMap;

use motion_viewer::layout::{CAMERA_POSITION, LOOK_TARGET, send_layout};
use motion_viewer::rerun_recorder::Side;
use rerun::components::{Position3D, Text};
use rerun::log::LogMsg;

use crate::rows::{Row, memory, rows};

fn layout_rows(names: &[(Side, String)]) -> Vec<Row> {
    let (stream, storage) = memory();
    send_layout(&stream, names).expect("sent");
    rows(&storage)
}

/// The texts of a component in all rows.
fn all_texts(rows: &[Row], component: &str) -> Vec<String> {
    rows.iter()
        .flat_map(|row| row.get::<Text>(component))
        .map(|text| text.to_string())
        .collect()
}

/// Checks that there are `count` 3D views, and for each of them one row with the fixed camera, in the
/// store of the view and where rerun looks for it.
pub fn assert_every_view_has_its_camera(rows: &[Row], count: usize) {
    let views: Vec<_> = rows
        .iter()
        .filter(|row| {
            row.get::<Text>("ViewBlueprint:class_identifier")
                .iter()
                .any(|class| class.as_str() == "3D")
        })
        .map(|view| {
            let camera = view.path.join(&"EyeControls3D".into());
            (view.store.clone(), camera)
        })
        .collect();
    assert_eq!(views.len(), count);
    let cameras: Vec<_> = rows
        .iter()
        .filter(|row| row.has("EyeControls3D:position"))
        .collect();
    let places: Vec<_> = cameras
        .iter()
        .map(|row| (row.store.clone(), row.path.clone()))
        .collect();
    assert_eq!(places, views);
    for camera in cameras {
        assert_eq!(camera.times, BTreeMap::from([("blueprint".to_owned(), 0)]));
        assert_eq!(
            camera.get::<Position3D>("EyeControls3D:position"),
            [Position3D::from(CAMERA_POSITION)]
        );
        assert_eq!(
            camera.get::<Position3D>("EyeControls3D:look_target"),
            [Position3D::from(LOOK_TARGET)]
        );
    }
}

// AC: MP-04.4
#[test]
fn two_episodes_get_two_views() {
    let rows = layout_rows(&[
        (Side::A, "fall.episode.msgpack".to_owned()),
        (Side::B, "stand.episode.msgpack".to_owned()),
    ]);
    let views: Vec<(String, String, String)> = rows
        .iter()
        .filter(|row| row.has("ViewBlueprint:class_identifier"))
        .map(|row| {
            let text = |component| row.get::<Text>(component)[0].to_string();
            (
                text("ViewBlueprint:class_identifier"),
                text("ViewBlueprint:display_name"),
                text("ViewBlueprint:space_origin"),
            )
        })
        .collect();
    let expected = [
        ("3D", "A: fall.episode.msgpack", "/a/follow"),
        ("3D", "B: stand.episode.msgpack", "/b/follow"),
        ("TimeSeries", "Helper share", "/"),
    ]
    .map(|(class, name, origin)| (class.to_owned(), name.to_owned(), origin.to_owned()));
    assert_eq!(views, expected);
    assert_eq!(
        all_texts(&rows, "ViewContents:query"),
        ["/a/**", "/b/**", "/a/plots/**", "/b/plots/**"]
    );
    assert_eq!(all_texts(&rows, "TimePanelBlueprint:timeline"), ["time"]);
    let shares: Vec<f32> = rows
        .iter()
        .flat_map(|row| row.get::<rerun::Float32>("ContainerBlueprint:row_shares"))
        .map(|share| share.0)
        .collect();
    assert_eq!(shares, [4.0, 1.0]);
}

#[test]
fn one_episode_gets_one_view() {
    let rows = layout_rows(&[(Side::B, "x".to_owned())]);
    assert_eq!(
        all_texts(&rows, "ViewBlueprint:display_name"),
        ["B: x", "Helper share"]
    );
}

#[test]
fn the_layout_becomes_active_and_the_default_once_it_is_complete() {
    let (stream, storage) = memory();
    send_layout(&stream, &[(Side::A, "x".to_owned())]).expect("sent");
    let messages: Vec<LogMsg> = storage
        .take()
        .into_iter()
        .filter(|message| message.store_id().is_blueprint())
        .collect();
    let commands = messages
        .iter()
        .filter(|message| matches!(message, LogMsg::BlueprintActivationCommand(_)));
    assert_eq!(commands.count(), 1);
    let Some(LogMsg::BlueprintActivationCommand(last)) = messages.last() else {
        panic!("the activation is not the last message");
    };
    // A viewer that shows an older recording keeps its active layout when only the default changes.
    assert!(last.make_active && last.make_default);
    assert!(messages.iter().all(|m| *m.store_id() == last.blueprint_id));
}
