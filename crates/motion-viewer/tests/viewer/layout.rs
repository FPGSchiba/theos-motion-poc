//! The layout of one and of two episodes, read back from the messages it sends.

use motion_viewer::layout::layout;
use motion_viewer::rerun_recorder::Side;
use rerun::blueprint::BlueprintActivation;
use rerun::components::Text;

use crate::rows::{Row, memory, rows};

fn layout_rows(names: &[(Side, String)]) -> Vec<Row> {
    let (stream, storage) = memory();
    layout(names)
        .send(&stream, BlueprintActivation::default())
        .expect("sent");
    rows(&storage)
}

/// The texts of a component in all rows.
fn all_texts(rows: &[Row], component: &str) -> Vec<String> {
    rows.iter()
        .flat_map(|row| row.get::<Text>(component))
        .map(|text| text.to_string())
        .collect()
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
