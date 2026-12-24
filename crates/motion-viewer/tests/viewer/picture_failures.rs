//! A failed simulation stays visible: what is not finite is left out and noted once. Synthetic doll.

use motion_formats::episode::{Contact, ContactOther, Header, Step};
use motion_viewer::picture::Painter;

use crate::support::{close, doll_header, paint, rest_step};

const NAN: f32 = f32::NAN;

fn contact(part: u32, point: [f32; 3], normal: [f32; 3], impulse: f32) -> Contact {
    Contact {
        part,
        other: ContactOther::Ground,
        point,
        normal,
        impulse,
    }
}

fn painted(header: &Header, step: &Step) -> motion_viewer::picture::Picture {
    paint(header, step)
}

// AC: MP-04.2
#[test]
fn a_pelvis_that_is_not_finite_hides_the_body_below_it_and_the_ghost() {
    let header = doll_header();
    let mut step = rest_step(&header, 12);
    step.parts[0].position = [NAN, 1.0, 0.0];
    step.helper.force = [0.0, 100.0, 0.0];
    let picture = painted(&header, &step);
    assert!(picture.body[0].is_none());
    assert!(picture.body[1..].iter().all(Option::is_some));
    assert!(picture.ghost.iter().all(Option::is_none));
    assert_eq!(picture.follow, None);
    assert_eq!(picture.tiles.len(), 0);
    assert!(picture.helper.is_none());
    assert!(
        picture
            .notes
            .contains(&"body `pelvis`: not finite from step 12".to_owned())
    );
    assert!(
        picture
            .notes
            .contains(&"ghost `hand`: not finite from step 12".to_owned())
    );
    assert!(
        picture
            .notes
            .contains(&"helper force `pelvis`: not finite from step 12".to_owned())
    );
}

// AC: MP-04.2
#[test]
fn a_rotation_of_length_zero_is_not_drawn_and_the_ghost_follows() {
    let header = doll_header();
    let mut step = rest_step(&header, 3);
    step.parts[0].rotation = [0.0; 4];
    let picture = painted(&header, &step);
    assert!(picture.body[0].is_none());
    assert!(picture.ghost.iter().all(Option::is_none));
}

// AC: MP-04.2
#[test]
fn a_part_that_is_not_finite_is_the_only_one_left_out() {
    let header = doll_header();
    let mut step = rest_step(&header, 12);
    step.parts[4].rotation = [0.0, NAN, 0.0, 1.0];
    let picture = painted(&header, &step);
    assert!(picture.body[4].is_none());
    assert!(picture.body[..4].iter().all(Option::is_some));
    assert!(picture.ghost.iter().all(Option::is_some));
    assert_eq!(picture.notes, ["body `hand`: not finite from step 12"]);
}

// AC: MP-04.2
#[test]
fn a_target_that_is_not_finite_hides_only_the_ghost_below_its_joint() {
    let header = doll_header();
    // The axes are spine X, Y, Z, neck X, shoulder X, Z, wrist Y: the shoulder's Z is number 5.
    let mut step = rest_step(&header, 2);
    step.targets[5].angle = f32::INFINITY;
    let picture = painted(&header, &step);
    let hidden: Vec<bool> = picture.ghost.iter().map(Option::is_none).collect();
    assert_eq!(hidden, [false, false, false, true, true]);
    assert!(picture.body.iter().all(Option::is_some));
    assert_eq!(
        picture.notes,
        [
            "ghost `arm`: not finite from step 2",
            "ghost `hand`: not finite from step 2"
        ]
    );
}

// AC: MP-04.2
#[test]
fn a_force_that_is_not_finite_has_no_arrow_and_no_share() {
    let header = doll_header();
    let mut step = rest_step(&header, 5);
    step.helper.force = [0.0, NAN, 0.0];
    let picture = painted(&header, &step);
    assert!(picture.helper.is_none());
    assert_eq!(picture.helper_share, None);
    assert_eq!(
        picture.notes,
        [
            "helper force `pelvis`: not finite from step 5",
            "helper share `pelvis`: not finite from step 5"
        ]
    );
}

// AC: MP-04.2
#[test]
fn a_contact_that_is_not_finite_is_left_out_and_the_others_stay() {
    let header = doll_header();
    let mut step = rest_step(&header, 9);
    step.contacts = vec![
        contact(1, [0.0; 3], [0.0, 1.0, 0.0], 3.0),
        contact(3, [NAN, 0.0, 0.0], [0.0, 1.0, 0.0], 3.0),
        contact(0, [0.0; 3], [0.0, 1.0, 0.0], 3.0),
    ];
    let picture = painted(&header, &step);
    assert_eq!(picture.contacts.len(), 2);
    assert_eq!(picture.notes, ["contacts `arm`: not finite from step 9"]);
}

// AC: MP-04.2
#[test]
fn a_part_that_is_finite_again_comes_back_and_is_noted_once() {
    let header = doll_header();
    let mut painter = Painter::new(&header).expect("valid");
    let mut broken = rest_step(&header, 1);
    broken.parts[3].position = [NAN; 3];
    let steps = [rest_step(&header, 0), broken.clone(), rest_step(&header, 2)];
    let [first, second, third] = steps.map(|step| painter.step(&step).expect("fits"));
    assert_eq!(first.notes.len(), 0);
    assert!(second.body[3].is_none());
    assert_eq!(second.notes, ["body `arm`: not finite from step 1"]);
    assert_eq!(
        third.body[3].map(|p| p.position),
        Some(header.body.parts[3].position)
    );
    assert_eq!(third.notes.len(), 0);
    broken.step = 3;
    let fourth = painter.step(&broken).expect("fits");
    assert!(fourth.body[3].is_none());
    assert!(fourth.notes.is_empty(), "{:?}", fourth.notes);
}

// AC: MP-04.2
#[test]
fn values_of_1e38_are_finite_and_shown_and_what_overflows_is_left_out() {
    let header = doll_header();
    let mut step = rest_step(&header, 0);
    step.parts[0].position = [1.0e38, 1.0, -1.0e38];
    step.helper.force = [1.0e38, 1.0e38, 1.0e38];
    step.contacts = vec![
        contact(1, [1.0e38; 3], [1.0, 0.0, 0.0], 1.0e30),
        contact(1, [0.0; 3], [1.0e38, 0.0, 0.0], 1.0e38),
    ];
    let picture = painted(&header, &step);
    assert!(picture.body[0].is_some());
    assert_eq!(picture.follow, Some([1.0e38, 0.0, -1.0e38]));
    assert_eq!(picture.tiles.len(), 0);
    assert!(picture.helper.is_some());
    assert_eq!(picture.contacts.len(), 1);
    assert!(close(&picture.contacts[0].origin, &[1.0e38; 3], 1.0e32));
    assert_eq!(picture.notes, ["contacts `chest`: not finite from step 0"]);
    assert!(picture.helper_share.is_some_and(f64::is_finite));
}
