//! Synthetic BVH text for the tests: a two-bone skeleton and an end site.
//!
//! Lines of the default text (counted from 1): `ROOT` 2, the root's `CHANNELS` 5, `JOINT` 6, the
//! joint's `CHANNELS` 9, `MOTION` 16, `Frames:` 17, `Frame Time:` 18, the frame rows from 19.

use motion_formats::clip::Source;
use motion_import::bvh::ImportOptions;

/// Channel order of the default hierarchy: Z, then X, then Y.
pub const ZXY: &str = "Zrotation Xrotation Yrotation";

/// The pieces of a BVH text that tests change.
#[derive(Clone)]
pub struct Spec {
    pub order: &'static str,
    /// The joint's extra position channels, with their values in every row to follow.
    pub spine_positions: bool,
    pub frames: String,
    pub frame_time: String,
    pub rows: Vec<String>,
}

impl Spec {
    /// Two frames at 30 Hz; the root at (10, 90, 20), the spine turned by nothing.
    pub fn new() -> Self {
        Self {
            order: ZXY,
            spine_positions: false,
            frames: "2".into(),
            frame_time: "0.0333333".into(),
            rows: vec!["10 90 20 0 0 0 0 0 0".into(), "11 91 21 0 0 0 0 0 0".into()],
        }
    }

    pub fn rows(mut self, rows: &[&str]) -> Self {
        self.rows = rows.iter().map(|r| (*r).to_string()).collect();
        self
    }

    pub fn frames(mut self, frames: &str) -> Self {
        self.frames = frames.into();
        self
    }

    pub fn frame_time(mut self, frame_time: &str) -> Self {
        self.frame_time = frame_time.into();
        self
    }

    pub fn order(mut self, order: &'static str) -> Self {
        self.order = order;
        self
    }

    pub fn spine_positions(mut self) -> Self {
        self.spine_positions = true;
        self
    }

    pub fn text(&self) -> String {
        let spine = if self.spine_positions {
            format!("6 Xposition Yposition Zposition {}", self.order)
        } else {
            format!("3 {}", self.order)
        };
        let mut text = format!(
            "HIERARCHY\nROOT Hips\n{{\n  OFFSET 0 90 0\n  CHANNELS 6 Xposition Yposition Zposition {order}\n\
             \x20 JOINT Spine\n  {{\n    OFFSET 0 10 0\n    CHANNELS {spine}\n    End Site\n    {{\n\
             \x20     OFFSET 0 5 0\n    }}\n  }}\n}}\nMOTION\nFrames: {frames}\nFrame Time: {time}\n",
            order = self.order,
            frames = self.frames,
            time = self.frame_time,
        );
        for row in &self.rows {
            text.push_str(row);
            text.push('\n');
        }
        text
    }
}

/// The text with every line end written as `ending`.
pub fn with_line_ends(text: &str, ending: &str) -> String {
    text.replace('\n', ending)
}

pub fn options() -> ImportOptions {
    ImportOptions {
        name: "synthetic".into(),
        source: Source {
            title: "Synthetic test file".into(),
            url: "https://example.invalid/synthetic".into(),
            licence: "CC0-1.0".into(),
            file: None,
        },
        unit: 0.01,
    }
}
