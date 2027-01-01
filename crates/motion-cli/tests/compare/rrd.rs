//! What the tests read from an `.rrd` of the comparison.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use motion_compare::recordings::Side;
use motion_metrics::weight_of;
use re_log_encoding::Decoder;
use rerun::components::{Scalar, Text};
use rerun::log::{Chunk, LogMsg};
use rerun::{EntityPath, StoreKind};

use crate::ResultOf;
use crate::episodes::episode;

/// The names of the 3D views and the helper's plotted share of each side.
pub struct Shown {
    /// Sorted.
    pub views: Vec<String>,
    /// The shares below `/a` and below `/b`, each sorted.
    pub shares: [Vec<f64>; 2],
}

/// Decodes the recording at `rrd`.
pub fn shown(rrd: &Path) -> ResultOf<Shown> {
    let plots = ["a", "b"].map(|root| EntityPath::from(format!("/{root}/plots/helper_share")));
    let mut views = Vec::new();
    let mut shares = [Vec::new(), Vec::new()];
    for message in Decoder::<LogMsg>::decode_eager(BufReader::new(File::open(rrd)?))? {
        let LogMsg::ArrowMsg(store, message) = message? else {
            continue;
        };
        let chunk = Chunk::from_arrow_msg(&message)?;
        if store.kind() == StoreKind::Blueprint {
            views.extend(view(&chunk));
        } else if let Some(side) = plots.iter().position(|path| path == chunk.entity_path()) {
            let values = chunk.iter_component::<Scalar>("Scalars:scalars".into());
            shares[side].extend(
                values
                    .flat_map(|row| row.as_slice().to_vec())
                    .map(|v| v.0.0),
            );
        }
    }
    views.sort();
    for side in &mut shares {
        side.sort_by(f64::total_cmp);
    }
    Ok(Shown { views, shares })
}

/// The names that a part of the layout gives to 3D views.
fn view(chunk: &Chunk) -> Vec<String> {
    let texts = |component: &'static str| -> Vec<String> {
        chunk
            .iter_component::<Text>(component.into())
            .flat_map(|texts| texts.as_slice().to_vec())
            .map(|text| text.to_string())
            .collect()
    };
    if texts("ViewBlueprint:class_identifier").contains(&"3D".to_owned()) {
        texts("ViewBlueprint:display_name")
    } else {
        Vec::new()
    }
}

/// The helper's share in every step of the synthetic recording of `scene` on `side`, sorted. It is
/// another one for every scene and side.
pub fn shares_of(scene: &str, side: Side) -> Vec<f64> {
    let episode = episode(scene, side);
    let header = episode.header();
    let weight = weight_of(&header.body, header.physics.gravity);
    let steps = episode.steps().iter();
    let mut shares: Vec<_> = steps
        .map(|step| f64::from(step.helper.force[1]) / weight)
        .collect();
    shares.sort_by(f64::total_cmp);
    shares
}
