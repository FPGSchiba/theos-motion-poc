//! What a malformed BVH file is refused with: the variant and the line.

use motion_import::bvh::{ImportError, import};

use crate::support::{Spec, options, with_line_ends};

fn refuse(bytes: &[u8]) -> ImportError {
    import(bytes, &options()).expect_err("the file is refused")
}

fn malformed_line(bytes: &[u8]) -> usize {
    match refuse(bytes) {
        ImportError::Malformed { line, .. } => line,
        other => panic!("not Malformed: {other:?}"),
    }
}

fn text_line(text: &str) -> usize {
    malformed_line(text.as_bytes())
}

// AC: MP-03.1
#[test]
fn a_short_row_names_its_line() {
    let rows = ["10 90 20 0 0 0 0 0 0", "11 91 21 0 0 0 0 0"];
    assert_eq!(text_line(&Spec::new().rows(&rows).text()), 20);
}

// AC: MP-03.1
#[test]
fn a_short_row_names_its_line_with_crlf_bare_cr_a_bom_and_a_blank_line() {
    let rows = ["10 90 20 0 0 0 0 0 0", "11 91 21 0 0 0 0 0"];
    let plain = Spec::new().rows(&rows).text();
    assert_eq!(text_line(&with_line_ends(&plain, "\r\n")), 20);
    assert_eq!(text_line(&with_line_ends(&plain, "\r")), 20);
    assert_eq!(text_line(&format!("\u{feff}{plain}")), 20);
    assert_eq!(text_line(&plain.replace("\n11 ", "\n\n11 ")), 21);
    let blank_crlf = with_line_ends(&plain.replace("\n11 ", "\n\n11 "), "\r\n");
    assert_eq!(text_line(&blank_crlf), 21);
}

// AC: MP-03.1
#[test]
fn a_missing_frame_names_the_last_line() {
    assert_eq!(text_line(&Spec::new().frames("3").text()), 20);
}

// AC: MP-03.1
#[test]
fn an_extra_frame_names_its_line() {
    assert_eq!(text_line(&Spec::new().frames("1").text()), 20);
}

// AC: MP-03.1
#[test]
fn an_extra_value_names_its_line() {
    let rows = ["10 90 20 0 0 0 0 0 0 0", "11 91 21 0 0 0 0 0 0"];
    assert_eq!(text_line(&Spec::new().rows(&rows).text()), 19);
}

// AC: MP-03.1
#[test]
fn nan_names_its_line() {
    let rows = ["10 90 20 0 0 0 0 0 0", "11 NaN 21 0 0 0 0 0 0"];
    assert_eq!(text_line(&Spec::new().rows(&rows).text()), 20);
}

// AC: MP-03.1
#[test]
fn a_bad_number_names_its_line() {
    let rows = ["10 90 20 0 0 0 0 0 0", "11 1.2.3 21 0 0 0 0 0 0"];
    assert_eq!(text_line(&Spec::new().rows(&rows).text()), 20);
}

// AC: MP-03.1
#[test]
fn an_unknown_channel_names_its_line() {
    let text = Spec::new().text().replace("Yrotation", "Wrotation");
    assert_eq!(text_line(&text), 5);
}

// AC: MP-03.1
#[test]
fn a_missing_closing_brace_names_the_line_where_it_was_needed() {
    let text = Spec::new().text().replace("}\nMOTION", "MOTION");
    assert_eq!(text_line(&text), 15);
}

// AC: MP-03.1
#[test]
fn a_duplicate_name_names_its_line() {
    let text = Spec::new().text().replace("JOINT Spine", "JOINT Hips");
    assert_eq!(text_line(&text), 6);
}

// AC: MP-03.1
#[test]
fn frame_time_zero_names_the_frame_time_line() {
    assert_eq!(text_line(&Spec::new().frame_time("0").text()), 18);
}

// AC: MP-03.1
#[test]
fn a_frame_time_that_is_no_usable_rate_names_the_frame_time_line() {
    for time in ["1e-50", "1e-300", "1e60", "33.3333", "1e30", "0.0000001"] {
        assert_eq!(
            text_line(&Spec::new().frame_time(time).text()),
            18,
            "{time}"
        );
    }
}

// AC: MP-03.1
#[test]
fn a_frame_time_split_over_lines_names_the_line_of_its_time_word() {
    let text = Spec::new().frame_time("1e60").text();
    let split = text.replace("Frame Time: 1e60", "Frame\nTime: 1e60");
    assert_eq!(text_line(&split), 19);
}

// AC: MP-03.1
#[test]
fn an_empty_file_is_line_1() {
    assert_eq!(malformed_line(b""), 1);
}

// AC: MP-03.1
#[test]
fn bytes_that_are_not_utf8_name_the_line_of_the_bad_byte() {
    let mut bytes = b"HIERARCHY\nROOT H".to_vec();
    bytes.push(0xff);
    bytes.extend_from_slice(b"ps\n{\n");
    assert_eq!(malformed_line(&bytes), 2);
    let crlf = bytes.iter().flat_map(|&b| {
        if b == b'\n' {
            vec![b'\r', b'\n']
        } else {
            vec![b]
        }
    });
    assert_eq!(malformed_line(&crlf.collect::<Vec<_>>()), 2);
}

// AC: MP-03.1
#[test]
fn a_second_root_names_its_line() {
    let text = Spec::new().text().replace(
        "MOTION\n",
        "ROOT Other\n{\n  OFFSET 0 0 0\n  CHANNELS 3 Zrotation Xrotation Yrotation\n}\nMOTION\n",
    );
    let text = text.replace(
        "0 0 0\n11 91 21 0 0 0 0 0 0",
        "0 0 0 0 0 0\n11 91 21 0 0 0 0 0 0 0 0 0",
    );
    let text = text.replace("10 90 20 0 0 0 0 0 0\n", "10 90 20 0 0 0 0 0 0 0 0 0\n");
    match refuse(text.as_bytes()) {
        ImportError::SecondRoot { line } => assert_eq!(line, 16),
        other => panic!("not SecondRoot: {other:?}"),
    }
}

// AC: MP-03.1
#[test]
fn a_joint_named_root_is_no_second_root() {
    let text = Spec::new().text().replace("JOINT Spine", "JOINT ROOT");
    assert!(import(text.as_bytes(), &options()).is_ok());
}

// AC: MP-03.1
#[test]
fn a_bone_that_moves_names_the_line_of_the_first_row_that_moves() {
    let rows = [
        "10 90 20 0 0 0 0 0 0 0 0 0",
        "10 90 20 0 0 0 0 0 0 0 0 0",
        "10 90 20 0 0 0 0 0 5 0 0 0",
    ];
    match refuse(
        Spec::new()
            .spine_positions()
            .frames("3")
            .rows(&rows)
            .text()
            .as_bytes(),
    ) {
        ImportError::MovingBone { line, bone } => {
            assert_eq!((line, bone.as_str()), (21, "Spine"));
        }
        other => panic!("not MovingBone: {other:?}"),
    }
}

// AC: MP-03.1
#[test]
fn a_bone_that_switches_between_0_and_its_offset_names_the_row_of_the_switch() {
    let rows = ["10 90 20 0 0 0 0 0 0 0 0 0", "10 90 20 0 0 0 0 10 0 0 0 0"];
    match refuse(Spec::new().spine_positions().rows(&rows).text().as_bytes()) {
        ImportError::MovingBone { line, bone } => {
            assert_eq!((line, bone.as_str()), (20, "Spine"));
        }
        other => panic!("not MovingBone: {other:?}"),
    }
}

// AC: MP-03.1
#[test]
fn a_bone_that_stays_at_its_offset_is_fine() {
    let rows = ["10 90 20 0 0 0 0 10 0 0 0 0", "10 90 20 0 0 0 0 10 0 0 0 0"];
    let text = Spec::new().spine_positions().rows(&rows).text();
    assert!(import(text.as_bytes(), &options()).is_ok());
}

// AC: MP-03.1
#[test]
fn one_frame_is_too_few() {
    let text = Spec::new()
        .frames("1")
        .rows(&["10 90 20 0 0 0 0 0 0"])
        .text();
    match refuse(text.as_bytes()) {
        ImportError::TooFewFrames { line, frames } => assert_eq!((line, frames), (17, 1)),
        other => panic!("not TooFewFrames: {other:?}"),
    }
}

// AC: MP-03.1
#[test]
fn no_frames_are_too_few() {
    match refuse(Spec::new().frames("0").rows(&[]).text().as_bytes()) {
        ImportError::TooFewFrames { line, frames } => assert_eq!((line, frames), (17, 0)),
        other => panic!("not TooFewFrames: {other:?}"),
    }
}

// AC: MP-03.1
#[test]
fn a_unit_that_is_no_length_is_refused() {
    for unit in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut options = options();
        options.unit = unit;
        let error = import(Spec::new().text().as_bytes(), &options).expect_err("refused");
        assert!(matches!(error, ImportError::Unit), "unit {unit}");
    }
}

const SECOND_ROOT: &str =
    "ROOT Other\n{\n  OFFSET 0 0 0\n  CHANNELS 3 Zrotation Xrotation Yrotation\n}\n";

fn with_second_root_rows(text: &str) -> String {
    text.replace("0 0 0 0 0 0\n", "0 0 0 0 0 0 0 0 0\n")
}

fn second_root_line(text: &str) -> usize {
    match refuse(text.as_bytes()) {
        ImportError::SecondRoot { line } => line,
        other => panic!("not SecondRoot: {other:?}"),
    }
}

fn too_few_line(text: &str) -> usize {
    match refuse(text.as_bytes()) {
        ImportError::TooFewFrames { line, .. } => line,
        other => panic!("not TooFewFrames: {other:?}"),
    }
}

fn one_frame() -> Spec {
    Spec::new().frames("1").rows(&["10 90 20 0 0 0 0 0 0"])
}

// AC: MP-03.1
#[test]
fn a_second_root_on_the_line_of_a_closing_brace_names_that_line() {
    let text = Spec::new().text().replace(
        "}\nMOTION",
        "}  ROOT Other { OFFSET 0 0 0 CHANNELS 3 Zrotation Xrotation Yrotation }\nMOTION",
    );
    assert_eq!(second_root_line(&with_second_root_rows(&text)), 15);
}

// AC: MP-03.1
#[test]
fn a_joint_named_root_on_a_line_of_its_own_is_no_root() {
    let text = Spec::new().text().replace("JOINT Spine", "JOINT\nROOT");
    let text = text.replace("MOTION\n", &format!("{SECOND_ROOT}MOTION\n"));
    assert_eq!(second_root_line(&with_second_root_rows(&text)), 17);
}

// AC: MP-03.1
#[test]
fn roots_named_root_are_found_by_their_declaration() {
    let text = Spec::new().text().replace("ROOT Hips", "ROOT ROOT");
    let text = text.replace(
        "MOTION\n",
        &format!("{}MOTION\n", SECOND_ROOT.replace("Other", "My ROOT")),
    );
    assert_eq!(second_root_line(&with_second_root_rows(&text)), 16);
}

// AC: MP-03.1
#[test]
fn frames_on_the_line_of_motion_names_that_line() {
    let text = one_frame()
        .text()
        .replace("MOTION\nFrames:", "MOTION Frames:");
    assert_eq!(too_few_line(&text), 16);
}

// AC: MP-03.1
#[test]
fn a_joint_called_frames_is_not_the_header() {
    let text = one_frame().text().replace("JOINT Spine", "JOINT Frames");
    assert_eq!(too_few_line(&text), 17);
}

// AC: MP-03.1
#[test]
fn frames_colon_and_number_on_lines_of_their_own_name_the_line_of_frames() {
    let text = one_frame().text().replace("Frames: 1\n", "Frames\n:\n1\n");
    assert_eq!(too_few_line(&text), 17);
}

// AC: MP-03.1
#[test]
fn past_the_end_is_the_last_line_that_is_not_blank() {
    let text = format!("{}\n\n  \n", Spec::new().frames("3").text());
    assert_eq!(text_line(&text), 20);
}
