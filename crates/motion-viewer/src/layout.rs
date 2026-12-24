//! How the views are laid out: the episodes next to each other, the plot below (§6.5).

use rerun::blueprint::{
    Blueprint, ContainerLike, Horizontal, Spatial3DView, TimePanel, TimeSeriesView, Vertical,
};

use crate::rerun_recorder::{FOLLOW, PLOTS, Side, TIME};

/// The heights of the 3D views and of the plot, relative to each other.
const ROW_SHARES: [f32; 2] = [4.0, 1.0];

/// The layout for episodes shown side by side, each with the name of its view.
///
/// Every episode has a 3D view that follows its own body; the helper shares are in one plot below.
#[must_use]
pub fn layout(names: &[(Side, String)]) -> Blueprint {
    let views = names.iter().map(|(side, name)| {
        let root = side.root();
        ContainerLike::from(
            Spatial3DView::new(format!("{}: {name}", side.label()))
                .with_origin(format!("/{root}/{FOLLOW}"))
                .with_contents([format!("/{root}/**")]),
        )
    });
    let plots = [Side::A, Side::B].map(|side| format!("/{}/{PLOTS}/**", side.root()));
    let plot = TimeSeriesView::new("Helper share").with_contents(plots);
    let rows = [Horizontal::new(views).into(), plot.into()];
    Blueprint::new(Vertical::new(rows).with_row_shares(ROW_SHARES))
        .with_time_panel(TimePanel::new().with_timeline(TIME))
}
