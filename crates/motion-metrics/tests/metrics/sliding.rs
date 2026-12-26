//! Tests of foot sliding (task 3). Every episode is synthetic: a foot of the walker is moved by
//! hand in every step, so the way of its contact is known.

use motion_formats::episode::{Contact, ContactOther, EndReason, Step};
use motion_metrics::{step_slide, touches_ground};

use crate::support::{episode, episode_with, ground_contact, header, index, measures, value};

const NO_TURN: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
/// The radius of the balls of the walker.
const RADIUS: f32 = 0.0625;

/// A change that puts `part` where `pose` says in every step, and gives it the contact `contact`
/// says, if any.
fn drive(
    part: &'static str,
    pose: impl Fn(u32) -> ([f32; 3], [f32; 4]),
    contact: impl Fn(u32, [f32; 3]) -> Vec<Contact>,
) -> impl Fn(u32, &mut Step) {
    move |n, step| {
        let (position, rotation) = pose(n);
        let state = &mut step.parts[index(part)];
        state.position = position;
        state.rotation = rotation;
        step.contacts.extend(contact(n, position));
    }
}

/// `n` millimetres, as a float.
fn mm(n: u32) -> f32 {
    f32::from(u16::try_from(n).expect("small")) * 0.001
}

/// The left foot moves `speed` millimetres along x per step, and touches in the steps `touching`
/// says, at the point under its centre.
fn sliding_foot(speed: u32, touching: impl Fn(u32) -> bool) -> impl Fn(u32, &mut Step) {
    drive(
        "left_foot",
        move |n| ([mm(n * speed), RADIUS, 0.0], NO_TURN),
        move |n, at| {
            if touching(n) {
                vec![ground_contact("left_foot", [at[0], 0.0, 0.0])]
            } else {
                Vec::new()
            }
        },
    )
}

fn sliding_of(change: impl Fn(u32, &mut Step), steps: u32) -> (f64, Option<f64>) {
    let measures = measures(&episode(steps, change));
    let footsteps = value(&measures, "footsteps").expect("always written");
    (footsteps, value(&measures, "foot_sliding"))
}

fn close(value: Option<f64>, expected: f64, tolerance: f64) {
    let value = value.expect("written");
    assert!(
        (value - expected).abs() < tolerance,
        "{value} vs {expected}"
    );
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_foot_moving_1_mm_per_step_slides_10_mm_in_one_footstep() {
    let (footsteps, sliding) = sliding_of(sliding_foot(1, |n| n <= 10), 20);
    assert!((footsteps - 1.0).abs() < 1e-9);
    close(sliding, 10.0, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_unit_of_foot_sliding_is_mm_per_footstep() {
    let measures = measures(&episode(20, sliding_foot(1, |n| n <= 10)));
    let unit = |name: &str| {
        measures
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.unit.as_str())
    };
    assert_eq!(unit("foot_sliding"), Some("mm per footstep"));
    assert_eq!(unit("footsteps"), Some("count"));
}

// AC: MP-07.1, MP-07.3
#[test]
fn forth_and_back_counts_the_way_and_not_the_distance() {
    let change = drive(
        "left_foot",
        |n| ([mm(n % 2), RADIUS, 0.0], NO_TURN),
        |n, at| {
            if n <= 10 {
                vec![ground_contact("left_foot", [at[0], 0.0, 0.0])]
            } else {
                Vec::new()
            }
        },
    );
    let (_, sliding) = sliding_of(change, 20);
    close(sliding, 10.0, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_ball_rolling_without_slipping_slides_almost_nothing() {
    // The ball turns clockwise by 1 mm over its radius per step, and its contact is its lowest
    // point.
    let change = drive(
        "left_foot",
        |n| {
            let angle = -mm(n) / RADIUS;
            let (sin, cos) = (angle / 2.0).sin_cos();
            ([mm(n), RADIUS, 0.0], [0.0, 0.0, sin, cos])
        },
        |n, at| {
            if n <= 10 {
                vec![ground_contact("left_foot", [at[0], 0.0, 0.0])]
            } else {
                Vec::new()
            }
        },
    );
    let (footsteps, sliding) = sliding_of(change, 20);
    assert!((footsteps - 1.0).abs() < 1e-9);
    let sliding = sliding.expect("written");
    assert!(sliding < 0.01, "{sliding}");
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_foot_turning_on_the_spot_slides() {
    // 0.1 rad about Y per step, the contact 0.05 m from the centre: a chord of the circle.
    let change = drive(
        "left_foot",
        |n| {
            let (sin, cos) = (0.05 * f32::from(u8::try_from(n).expect("small"))).sin_cos();
            ([0.0, RADIUS, 0.0], [0.0, sin, 0.0, cos])
        },
        |n, _| {
            if n > 10 {
                return Vec::new();
            }
            let angle = 0.1 * f32::from(u8::try_from(n).expect("small"));
            let at = [0.05 * angle.cos(), 0.0, -0.05 * angle.sin()];
            vec![ground_contact("left_foot", at)]
        },
    );
    let (_, sliding) = sliding_of(change, 20);
    let chord = 2.0 * 0.05 * f64::sin(0.05);
    close(sliding, 10.0 * chord * 1000.0, 1e-2);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_point_moving_along_the_normal_only_does_not_slide() {
    let change = drive(
        "left_foot",
        |n| ([0.0, RADIUS + mm(n), 0.0], NO_TURN),
        |n, at| {
            if n <= 10 {
                vec![ground_contact("left_foot", [0.0, at[1] - RADIUS, 0.0])]
            } else {
                Vec::new()
            }
        },
    );
    let (_, sliding) = sliding_of(change, 20);
    close(sliding, 0.0, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_slope_normal_takes_out_exactly_the_part_along_it() {
    // 1 mm along x per step, normal (0.6, 0.8, 0): 0.8 mm is left per step.
    let change = drive(
        "left_foot",
        |n| ([mm(n), RADIUS, 0.0], NO_TURN),
        |n, at| {
            if n > 10 {
                return Vec::new();
            }
            let mut contact = ground_contact("left_foot", [at[0], 0.0, 0.0]);
            contact.normal = [0.6, 0.8, 0.0];
            vec![contact]
        },
    );
    let (_, sliding) = sliding_of(change, 20);
    close(sliding, 8.0, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn contacts_are_averaged_with_their_impulses_as_weights() {
    // 4 mm along x per step. The first contact's normal leaves 1 mm of it, the second's 4 mm.
    let change = drive(
        "left_foot",
        |n| ([mm(n * 4), RADIUS, 0.0], NO_TURN),
        |n, at| {
            if n > 10 {
                return Vec::new();
            }
            let mut first = ground_contact("left_foot", [at[0] - 0.05, 0.0, 0.0]);
            first.normal = [15.0_f32.sqrt() / 4.0, 0.25, 0.0];
            first.impulse = 3.0;
            let mut second = ground_contact("left_foot", [at[0] + 0.05, 0.0, 0.0]);
            second.impulse = 1.0;
            vec![first, second]
        },
    );
    let (_, sliding) = sliding_of(change, 20);
    close(sliding, 10.0 * 1.75, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn contacts_without_impulse_are_averaged_plainly() {
    let change = drive(
        "left_foot",
        |n| ([mm(n * 4), RADIUS, 0.0], NO_TURN),
        |n, at| {
            if n > 10 {
                return Vec::new();
            }
            let mut first = ground_contact("left_foot", [at[0] - 0.05, 0.0, 0.0]);
            first.normal = [15.0_f32.sqrt() / 4.0, 0.25, 0.0];
            first.impulse = 0.0;
            let mut second = ground_contact("left_foot", [at[0] + 0.05, 0.0, 0.0]);
            second.impulse = 0.0;
            vec![first, second]
        },
    );
    let (_, sliding) = sliding_of(change, 20);
    close(sliding, 10.0 * 2.5, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_gap_of_2_steps_is_bridged_and_no_slide_is_counted_across_it() {
    // Touching 0 to 4 and 7 to 11: one footstep with 4 + 4 slides.
    let (footsteps, sliding) = sliding_of(sliding_foot(1, |n| n <= 4 || (7..=11).contains(&n)), 20);
    assert!((footsteps - 1.0).abs() < 1e-9);
    close(sliding, 8.0, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_gap_of_3_steps_makes_two_footsteps() {
    let (footsteps, sliding) = sliding_of(sliding_foot(1, |n| n <= 4 || (8..=12).contains(&n)), 20);
    assert!((footsteps - 2.0).abs() < 1e-9);
    close(sliding, 4.0, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn two_touching_steps_are_no_footstep_and_their_slide_is_left_out() {
    let (footsteps, sliding) = sliding_of(sliding_foot(1, |n| (3..=4).contains(&n)), 20);
    assert!(footsteps.abs() < 1e-9);
    assert_eq!(sliding, None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn three_touching_steps_are_a_footstep() {
    let (footsteps, sliding) = sliding_of(sliding_foot(1, |n| (3..=5).contains(&n)), 20);
    assert!((footsteps - 1.0).abs() < 1e-9);
    close(sliding, 2.0, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_run_cut_by_the_fall_counts_as_it_is() {
    let foot = sliding_foot(1, |n| n <= 11);
    let episode = episode_with(header(), 12, EndReason::Fell, move |n, step| {
        foot(n, step);
        if n == 8 {
            step.contacts.push(ground_contact("pelvis", [0.0; 3]));
        }
    });
    let measures = measures(&episode);
    assert_eq!(value(&measures, "footsteps"), Some(1.0));
    close(value(&measures, "foot_sliding"), 7.0, 1e-3);
}

// AC: MP-07.1, MP-07.3
#[test]
fn both_feet_add_up() {
    let left = sliding_foot(1, |n| n <= 10);
    let right = drive(
        "right_foot",
        |n| ([-0.25 + mm(2 * n), RADIUS, 0.0], NO_TURN),
        |n, at| {
            if n <= 10 {
                vec![ground_contact("right_foot", [at[0], 0.0, 0.0])]
            } else {
                Vec::new()
            }
        },
    );
    let (footsteps, sliding) = sliding_of(
        move |n, step| {
            left(n, step);
            right(n, step);
        },
        20,
    );
    assert!((footsteps - 2.0).abs() < 1e-9);
    close(sliding, 15.0, 1e-2);
}

// AC: MP-07.1, MP-07.3
#[test]
fn another_part_or_a_contact_with_a_part_counts_nothing() {
    let change = |n: u32, step: &mut Step| {
        step.parts[index("hand")].position = [mm(n), 1.0, 0.0];
        if n <= 10 {
            step.contacts
                .push(ground_contact("hand", [mm(n), 0.0, 0.0]));
            let mut on_part = ground_contact("left_foot", [0.0; 3]);
            on_part.other = ContactOther::Part(u32::try_from(index("hand")).expect("few parts"));
            step.contacts.push(on_part);
        }
    };
    let (footsteps, sliding) = sliding_of(change, 20);
    assert!(footsteps.abs() < 1e-9);
    assert_eq!(sliding, None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_body_without_a_foot_has_no_footstep_and_no_sliding() {
    let mut header = header();
    for part in &mut header.body.parts {
        part.roles = part.roles.take().map(|roles| {
            roles
                .into_iter()
                .filter(|role| *role != motion_formats::body::Role::Foot)
                .collect()
        });
    }
    let foot = sliding_foot(1, |n| n <= 10);
    let episode = episode_with(header, 20, EndReason::Finished, foot);
    let measures = measures(&episode);
    assert_eq!(value(&measures, "footsteps"), Some(0.0));
    assert_eq!(value(&measures, "foot_sliding"), None);
}

/// The sum of the slides of `foot` over every step that touches after one that touches.
fn summed_slide(episode: &motion_metrics::Episode, foot: usize) -> f64 {
    episode
        .steps()
        .windows(2)
        .map(|pair| step_slide(&pair[0], &pair[1], foot))
        .sum()
}

// AC: MP-10.1
#[test]
fn the_slides_of_one_footstep_add_up_to_the_metric() {
    let episode = episode(20, sliding_foot(1, |n| n <= 10));
    let measures = measures(&episode);
    let footsteps = value(&measures, "footsteps").expect("written");
    let per_footstep = value(&measures, "foot_sliding").expect("written");
    let sum = summed_slide(&episode, index("left_foot"));
    assert!(
        (sum - per_footstep * footsteps / 1000.0).abs() < 1e-12,
        "{sum}"
    );
    assert!(sum > 0.0);
}

// AC: MP-10.1
#[test]
fn a_foot_that_touches_only_now_does_not_slide() {
    let episode = episode(5, sliding_foot(1, |n| n == 3));
    let foot = index("left_foot");
    let steps = episode.steps();
    assert!(!touches_ground(&steps[2], foot));
    assert!(touches_ground(&steps[3], foot));
    assert!(step_slide(&steps[2], &steps[3], foot).abs() < f64::EPSILON);
    assert!(step_slide(&steps[3], &steps[2], foot).abs() < f64::EPSILON);
}

// AC: MP-10.1
#[test]
fn touching_is_a_matter_of_the_ground_and_of_the_part() {
    let episode = episode(5, |_, step| {
        step.contacts.push(ground_contact("hand", [0.0; 3]));
        let mut on_part = ground_contact("left_foot", [0.0; 3]);
        on_part.other = ContactOther::Part(u32::try_from(index("hand")).expect("few parts"));
        step.contacts.push(on_part);
    });
    let step = &episode.steps()[0];
    assert!(touches_ground(step, index("hand")));
    assert!(!touches_ground(step, index("left_foot")));
    assert!(!touches_ground(step, 1000));
}

// AC: MP-10.1
#[test]
fn two_contacts_slide_as_their_impulses_weigh_them() {
    // Impulses 3 and 1, slides 1 mm and 4 mm per step: (3 * 1 + 1 * 4) / 4 = 1.75 mm.
    let change = drive(
        "left_foot",
        |n| ([mm(n * 4), RADIUS, 0.0], NO_TURN),
        |_, at| {
            let mut first = ground_contact("left_foot", [at[0] - 0.05, 0.0, 0.0]);
            first.normal = [15.0_f32.sqrt() / 4.0, 0.25, 0.0];
            first.impulse = 3.0;
            let mut second = ground_contact("left_foot", [at[0] + 0.05, 0.0, 0.0]);
            second.impulse = 1.0;
            vec![first, second]
        },
    );
    let episode = episode(4, change);
    let steps = episode.steps();
    let slide = step_slide(&steps[0], &steps[1], index("left_foot"));
    assert!((slide - 0.001_75).abs() < 1e-9, "{slide}");
}
