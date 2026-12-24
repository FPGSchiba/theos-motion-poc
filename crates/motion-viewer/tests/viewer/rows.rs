//! Reads back what a recorder wrote, row by row.

use std::collections::{BTreeMap, BTreeSet};

use rerun::external::arrow::array::{Array, ArrayData, ArrayRef};
use rerun::external::arrow::datatypes::DataType;
use rerun::log::{Chunk, LogMsg};
use rerun::sink::MemorySinkStorage;
use rerun::{EntityPath, FromArrow, RecordingStream, RecordingStreamBuilder, StoreId};

/// One row of an entity: its store, its times by timeline (none when static) and its components.
#[derive(Debug, Clone)]
pub struct Row {
    pub store: StoreId,
    pub path: EntityPath,
    pub times: BTreeMap<String, i64>,
    components: BTreeMap<String, ArrayRef>,
}

impl Row {
    pub fn has(&self, component: &str) -> bool {
        self.components.contains_key(component)
    }

    pub fn is_clear(&self) -> bool {
        self.has("Clear:is_recursive")
    }

    /// The values of a component; empty when the row does not have it.
    pub fn get<C: FromArrow>(&self, component: &str) -> Vec<C> {
        self.components.get(component).map_or(Vec::new(), |array| {
            C::from_arrow(array.as_ref()).expect("the type of the component")
        })
    }

    pub fn step(&self) -> Option<i64> {
        self.times.get("step").copied()
    }

    /// Whether every float in the row is finite.
    pub fn is_finite(&self) -> bool {
        self.components
            .values()
            .all(|array| floats_are_finite(&array.to_data()))
    }
}

fn floats_are_finite(data: &ArrayData) -> bool {
    let range = data.offset()..data.offset() + data.len();
    let here = match data.data_type() {
        DataType::Float32 => data.buffers()[0].typed_data::<f32>()[range]
            .iter()
            .all(|v| v.is_finite()),
        DataType::Float64 => data.buffers()[0].typed_data::<f64>()[range]
            .iter()
            .all(|v| v.is_finite()),
        _ => true,
    };
    here && data.child_data().iter().all(floats_are_finite)
}

pub fn memory() -> (RecordingStream, MemorySinkStorage) {
    RecordingStreamBuilder::new("motion-viewer-test")
        .enabled(true)
        .memory()
        .expect("a memory stream")
}

/// Every row in the order it was written, without rerun's own properties of the recording.
pub fn rows(storage: &MemorySinkStorage) -> Vec<Row> {
    rows_of(storage.take())
}

/// The same for messages from anywhere, such as an `.rrd`.
pub fn rows_of(messages: impl IntoIterator<Item = LogMsg>) -> Vec<Row> {
    let mut rows = Vec::new();
    for message in messages {
        let LogMsg::ArrowMsg(store, message) = message else {
            continue;
        };
        let chunk = Chunk::from_arrow_msg(&message).expect("a chunk");
        if chunk.entity_path().is_reserved() {
            continue;
        }
        for (index, id) in chunk.row_ids().enumerate() {
            let times = chunk
                .timelines()
                .iter()
                .map(|(name, column)| (name.to_string(), column.times_raw()[index]))
                .collect();
            let components = chunk
                .components()
                .component_descriptors()
                .filter_map(|descriptor| {
                    let list = chunk.components().get_array(descriptor.component)?;
                    list.is_valid(index)
                        .then(|| (descriptor.component.to_string(), list.value(index)))
                })
                .collect();
            let path = chunk.entity_path().clone();
            rows.push((
                id,
                Row {
                    store: store.clone(),
                    path,
                    times,
                    components,
                },
            ));
        }
    }
    rows.sort_by_key(|(id, _)| *id);
    rows.into_iter().map(|(_, row)| row).collect()
}

/// The rows of the entity whose path is made of these unescaped parts.
pub fn at(rows: &[Row], parts: &[&str]) -> Vec<Row> {
    let path = path(parts);
    rows.iter().filter(|r| r.path == path).cloned().collect()
}

pub fn path(parts: &[&str]) -> EntityPath {
    parts
        .iter()
        .map(|part| rerun::EntityPathPart::new(*part))
        .collect()
}

pub fn paths(rows: &[Row]) -> BTreeSet<EntityPath> {
    rows.iter().map(|row| row.path.clone()).collect()
}
