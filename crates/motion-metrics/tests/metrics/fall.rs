//! Tests of the fall rule and the measured steps (task 2). Every episode is synthetic: the walker
//! at rest, with the contacts or heights each test needs.

use motion_formats::episode::{ContactOther, EndReason, Header, Step};
use motion_formats::ground::{self, Ground};
use motion_metrics::{BrokenAt, FallRule, Measured, MetricsError};

use crate::support::{
    episode, episode_with, fall_in_step, ground_contact, header, index, measures, value,
};

fn rule(header: &Header) -> FallRule {
    FallRule::new(&header.body, &header.scene.ground).expect("the ground is valid")
}

/// A change that puts the pelvis at `[x, y, z]` in step 0.
fn pelvis_at(y: f32, x: f32, z: f32) -> impl Fn(u32, &mut Step) {
    move |n, step| {
        if n == 0 {
            step.parts[index("pelvis")].position = [x, y, z];
        }
    }
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_pelvis_chest_or_head_on_the_ground_is_the_fall() {
    for part in ["pelvis", "chest", "head"] {
        let episode = episode(10, fall_in_step(part, 7));
        let measured = Measured::of(&episode).expect("not broken");
        assert_eq!(measured.fall(), Some(7), "{part}");
        assert_eq!(measured.steps().len(), 7, "{part}");
    }
}

// AC: MP-07.1, MP-07.3
#[test]
fn hands_and_feet_on_the_ground_are_no_fall() {
    for part in ["hand", "left_foot"] {
        let episode = episode(10, fall_in_step(part, 7));
        let measured = Measured::of(&episode).expect("not broken");
        assert_eq!(measured.fall(), None, "{part}");
        assert_eq!(measured.steps().len(), 10, "{part}");
    }
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_chest_on_a_part_is_no_fall() {
    let episode = episode(10, |n, step| {
        if n == 7 {
            let mut contact = ground_contact("chest", [0.0; 3]);
            contact.other = ContactOther::Part(u32::try_from(index("hand")).expect("few parts"));
            step.contacts.push(contact);
        }
    });
    assert_eq!(Measured::of(&episode).expect("not broken").fall(), None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_pelvis_below_half_its_rest_height_falls_on_flat_ground() {
    let header = header();
    let rule = rule(&header);
    let at = |y: f32| {
        let mut step = crate::support::steps(&header, 1, pelvis_at(y, 3.0, -2.0)).remove(0);
        step.contacts.clear();
        rule.is_fallen(&step)
    };
    assert!(at(0.49));
    assert!(!at(0.51));
}

/// A bumpy ground of cell 1 and size 2 with heights up to 0.5, the walker's pelvis at rest 1 m.
fn bumpy_header() -> Header {
    let mut header = header();
    header.scene.ground = Ground::Bumpy {
        friction: 0.8,
        height: 0.5,
        cell: 1.0,
        size: 2.0,
        seed: 7,
    };
    header
}

/// The limit under a pelvis at `(x, z)` is `expected + 0.5`: just below falls, just above not.
fn assert_limit(header: &Header, x: f32, z: f32, expected: f64) {
    let rule = rule(header);
    let limit = expected + 0.5;
    let at = |y: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the test heights are small"
        )]
        let y = y as f32;
        let step = crate::support::steps(header, 1, pelvis_at(y, x, z)).remove(0);
        rule.is_fallen(&step)
    };
    assert!(at(limit - 0.01), "below the limit at ({x}, {z})");
    assert!(!at(limit + 0.01), "above the limit at ({x}, {z})");
}

fn grid_height(header: &Header, x: usize, z: usize) -> f64 {
    let grid = ground::heights(&header.scene.ground)
        .expect("the ground is valid")
        .expect("the ground is bumpy");
    f64::from(grid.at(x, z).expect("the point is in the grid"))
}

// AC: MP-07.1, MP-07.3
#[test]
fn at_a_grid_point_the_limit_is_that_points_height_plus_half() {
    let header = bumpy_header();
    // The grid points lie at -1, 0 and 1 along both axes.
    for (gx, gz) in [(0, 0), (1, 1), (2, 0), (1, 2)] {
        #[expect(clippy::cast_precision_loss, reason = "the indices are 0 to 2")]
        let (x, z) = (gx as f32 - 1.0, gz as f32 - 1.0);
        assert_limit(&header, x, z, grid_height(&header, gx, gz));
    }
}

// AC: MP-07.1, MP-07.3
#[test]
fn in_the_middle_of_a_cell_the_limit_is_the_mean_of_its_corners() {
    let header = bumpy_header();
    let mean = |gx: usize, gz: usize| {
        [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .map(|(dx, dz)| grid_height(&header, gx + dx, gz + dz))
            .sum::<f64>()
            / 4.0
    };
    assert_limit(&header, -0.5, -0.5, mean(0, 0));
    assert_limit(&header, 0.5, 0.5, mean(1, 1));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_quarter_into_a_cell_the_limit_is_interpolated_bilinearly() {
    let header = bumpy_header();
    let h = |x, z| grid_height(&header, x, z);
    // A quarter of the way along x and three quarters along z of the cell (0, 0).
    let (fx, fz) = (0.25, 0.75);
    let expected = (1.0 - fx) * (1.0 - fz) * h(0, 0)
        + fx * (1.0 - fz) * h(1, 0)
        + (1.0 - fx) * fz * h(0, 1)
        + fx * fz * h(1, 1);
    assert_limit(&header, -0.75, -0.25, expected);
}

// AC: MP-07.1, MP-07.3
#[test]
fn outside_the_grid_the_limit_is_half_the_rest_height() {
    let header = bumpy_header();
    for (x, z) in [(5.0, 0.0), (0.0, -3.0), (-1.01, 0.0), (1.01, 1.01)] {
        assert_limit(&header, x, z, 0.0);
    }
}

// AC: MP-07.1, MP-07.3
#[test]
fn exactly_on_the_far_edge_the_grid_is_read() {
    let header = bumpy_header();
    assert_limit(&header, 1.0, 1.0, grid_height(&header, 2, 2));
    assert_limit(&header, 1.0, -1.0, grid_height(&header, 2, 0));
    assert_limit(&header, -1.0, 1.0, grid_height(&header, 0, 2));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_bumpy_ground_of_height_zero_acts_as_flat() {
    let mut header = bumpy_header();
    header.scene.ground = Ground::Bumpy {
        friction: 0.8,
        height: 0.0,
        cell: 1.0,
        size: 2.0,
        seed: 7,
    };
    for (x, z) in [(0.0, 0.0), (0.3, -0.7), (1.0, 1.0), (9.0, 9.0)] {
        assert_limit(&header, x, z, 0.0);
    }
}

// AC: MP-07.1
#[test]
fn an_invalid_ground_is_an_error() {
    let body = header().body;
    let ground = Ground::Bumpy {
        friction: 0.8,
        height: 0.1,
        cell: 1.0,
        size: 2.5,
        seed: 0,
    };
    assert!(FallRule::new(&body, &ground).is_err());
}

// AC: MP-07.1, MP-07.3
#[test]
fn an_episode_that_fell_without_a_falling_step_falls_after_its_last_step() {
    let episode = episode_with(header(), 10, EndReason::Fell, |_, _| {});
    let measured = Measured::of(&episode).expect("not broken");
    assert_eq!(measured.fall(), Some(10));
    assert_eq!(measured.steps().len(), 10);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_falling_step_wins_over_the_end_reason() {
    let episode = episode_with(header(), 10, EndReason::Fell, fall_in_step("head", 4));
    let measured = Measured::of(&episode).expect("not broken");
    assert_eq!(measured.fall(), Some(4));
    assert_eq!(measured.steps().len(), 4);
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_fall_in_step_0_leaves_no_measured_step() {
    let episode = episode(10, fall_in_step("pelvis", 0));
    let measured = Measured::of(&episode).expect("not broken");
    assert_eq!(measured.fall(), Some(0));
    assert_eq!(measured.steps().len(), 0);
    assert!(measured.seconds().abs() < 1e-12);
}

// AC: MP-07.1
#[test]
fn the_measured_time_is_steps_over_steps_per_second() {
    let episode = episode(90, |_, _| {});
    let measured = Measured::of(&episode).expect("not broken");
    assert!((measured.seconds() - 1.5).abs() < 1e-9);
    assert_eq!(measured.header().physics.steps_per_second, 60);
    assert_eq!(measured.fall(), None);
}

// AC: MP-07.1
#[test]
fn the_measured_time_follows_a_step_rate_other_than_60() {
    let mut header = header();
    header.physics.steps_per_second = 120;
    let episode = episode_with(header, 120, EndReason::Finished, |_, _| {});
    let measured = Measured::of(&episode).expect("not broken");
    assert!(
        (measured.seconds() - 1.0).abs() < 1e-9,
        "{}",
        measured.seconds()
    );
    let seconds = value(&measures(&episode), "measured_time").expect("written");
    assert!((seconds - 1.0).abs() < 1e-9, "{seconds}");
}

// AC: MP-07.1
#[test]
fn a_broken_episode_has_no_measured_steps() {
    let episode = episode(5, |n, step| {
        if n == 3 {
            step.helper.force[0] = f32::NAN;
        }
    });
    let error = Measured::of(&episode).expect_err("the episode is broken");
    assert!(matches!(
        error,
        MetricsError::Broken {
            at: BrokenAt::Step(3)
        }
    ));
}
