//! What a good BVH file becomes.

use motion_formats::clip::{self, Clip};
use motion_import::bvh::import;

use crate::support::{Spec, options, with_line_ends};

const TOLERANCE: f32 = 1e-6;

fn load(text: &str) -> Clip {
    import(text.as_bytes(), &options()).expect("the file imports")
}

fn assert_quat(actual: [f32; 4], expected: [f32; 4]) {
    for (a, e) in actual.iter().zip(expected) {
        assert!((a - e).abs() < TOLERANCE, "{actual:?} is not {expected:?}");
    }
}

// AC: MP-03.1
#[test]
fn zxy_angles_give_the_product_in_channel_order() {
    // Rz(90°) · Rx(90°) = (½, ½, ½, ½)
    let clip = load(
        &Spec::new()
            .rows(&["0 90 0 0 0 0 90 90 0", "0 90 0 0 0 0 0 0 0"])
            .text(),
    );
    assert_quat(clip.joints[0].rotations[0], [0.5, 0.5, 0.5, 0.5]);
    assert_quat(clip.joints[0].rotations[1], [0.0, 0.0, 0.0, 1.0]);
}

// AC: MP-03.1
#[test]
fn xyz_angles_give_the_product_in_channel_order() {
    // Rx(90°) · Rz(90°) = (½, -½, ½, ½); the file's angles are read per axis, not per column
    let order = "Xrotation Yrotation Zrotation";
    let clip = load(
        &Spec::new()
            .order(order)
            .rows(&["0 90 0 0 0 0 90 0 90", "0 90 0 0 0 0 0 0 0"])
            .text(),
    );
    assert_quat(clip.joints[0].rotations[0], [0.5, -0.5, 0.5, 0.5]);
}

// AC: MP-03.1
#[test]
fn the_root_turns_by_its_own_angles() {
    let clip = load(
        &Spec::new()
            .rows(&["0 90 0 90 0 0 0 0 0", "0 90 0 0 0 0 0 0 0"])
            .text(),
    );
    let s = std::f32::consts::FRAC_1_SQRT_2;
    assert_quat(clip.root.rotations[0], [0.0, 0.0, s, s]);
}

// AC: MP-03.1
#[test]
fn offsets_and_root_positions_are_scaled_by_the_unit() {
    let clip = load(&Spec::new().text());
    assert_eq!(clip.skeleton[0].offset, [0.0, 0.9, 0.0]);
    assert_eq!(clip.skeleton[1].offset, [0.0, 0.1, 0.0]);
    assert_eq!(clip.skeleton[1].parent.as_deref(), Some("Hips"));
    assert_eq!(clip.skeleton[0].parent, None);
}

// AC: MP-03.1
#[test]
fn a_root_offset_that_repeats_the_first_position_is_not_added() {
    // the OFFSET is (0, 90, 0), the channels say (0, 90, 0) in frame 0: the pelvis is at 0.9 m
    let clip = load(
        &Spec::new()
            .rows(&["0 90 0 0 0 0 0 0 0", "5 90 0 0 0 0 0 0 0"])
            .text(),
    );
    assert_eq!(clip.root.positions[0], [0.0, 0.9, 0.0]);
    assert_eq!(clip.root.positions[1], [0.05, 0.9, 0.0]);
}

// AC: MP-03.1
#[test]
fn end_sites_are_not_bones() {
    let clip = load(&Spec::new().text());
    let names: Vec<_> = clip.skeleton.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Hips", "Spine"]);
    assert_eq!(clip.joints.len(), 1);
    assert_eq!(clip.joints[0].joint, "Spine");
}

// AC: MP-03.1
#[test]
fn the_rate_is_the_inverse_frame_time_rounded_within_a_tenth_of_a_percent() {
    for (time, rate) in [
        ("0.0333333", 30.0),
        ("0.0083333", 120.0),
        ("0.04", 25.0),
        ("0.03", 100.0 / 3.0),
    ] {
        let clip = load(&Spec::new().frame_time(time).text());
        assert!((clip.rate - rate).abs() < 1e-4, "{time} gave {}", clip.rate);
    }
}

// AC: MP-03.1
#[test]
fn the_result_passes_the_clip_validator() {
    let clip = load(&Spec::new().text());
    clip::validate(&clip).expect("valid");
    assert_eq!(clip.frames(), 2);
    assert_eq!(clip.body, None);
    assert!(!clip.cyclic);
    assert_eq!(clip.name, "synthetic");
}

// AC: MP-03.1
#[test]
fn crlf_bom_bare_cr_and_blank_lines_load_to_the_same_clip() {
    let plain = Spec::new().text();
    let expected = load(&plain);
    let crlf = with_line_ends(&plain, "\r\n");
    let bare_cr = with_line_ends(&plain, "\r");
    let bom = format!("\u{feff}{plain}");
    let blanks = plain.replace("\n11 ", "\n\n\n11 ");
    for text in [crlf, bare_cr, bom, blanks] {
        assert_eq!(load(&text), expected);
    }
}

// AC: MP-03.1
#[test]
fn a_bone_whose_position_channels_stay_at_zero_or_at_its_offset_loads() {
    for rows in [
        ["0 90 0 0 0 0 0 0 0 0 0 0", "0 90 0 0 0 0 0 0 0 0 0 0"],
        ["0 90 0 0 0 0 0 10 0 0 0 0", "0 90 0 0 0 0 0 10 0 0 0 0"],
    ] {
        let clip = load(&Spec::new().spine_positions().rows(&rows).text());
        assert_eq!(clip.joints.len(), 1);
    }
}

// AC: MP-03.1
#[test]
fn rates_of_1_and_1000_frames_per_second_load() {
    for (time, rate) in [("1", 1.0), ("0.001", 1000.0)] {
        let clip = load(&Spec::new().frame_time(time).text());
        assert!((clip.rate - rate).abs() < 1e-3, "{time}: {}", clip.rate);
    }
}

// AC: MP-03.1
#[test]
fn the_same_text_gives_the_same_file_twice() {
    let a = clip::save(&load(&Spec::new().text())).expect("saves");
    let b = clip::save(&load(&Spec::new().text())).expect("saves");
    assert_eq!(a, b);
}
