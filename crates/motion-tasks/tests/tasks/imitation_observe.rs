//! The observation of `imitation`: each term on a state with a known answer, and what it must not
//! depend on. The states are made up in the test; no clip is read.

use glam::DVec3;
use motion_clips::rotation::{about_y, array, array3, exp, quat, vec3};
use motion_formats::body::{Body, Role};
use motion_formats::episode::{Contact, ContactOther, PartState, Step, Target};
use motion_formats::layout::Layout;
use motion_sim::world::empty_step;
use motion_tasks::TaskError;
use motion_tasks::imitation::layout::layout;
use motion_tasks::imitation::observe::{Observer, View};

use crate::synthetic::human;

const TOLERANCE: f32 = 1e-4;

/// The states of a body that is not at rest: every part has its own place, turn and speed.
pub(crate) fn busy(body: &Body) -> Vec<PartState> {
    (0..body.parts.len())
        .map(|i| {
            let k = f64::from(u16::try_from(i).expect("a small index"));
            let turn = exp(DVec3::new(0.1 * k, 0.05 * k - 0.3, 0.2 - 0.03 * k));
            PartState {
                position: array3(DVec3::new(0.1 * k, 1.0 + 0.02 * k, 0.3 - 0.05 * k)),
                rotation: array(turn),
                velocity: array3(DVec3::new(0.2 * k, -0.1, 0.4 - 0.1 * k)),
                angular_velocity: array3(DVec3::new(0.3, 0.1 * k, -0.2)),
            }
        })
        .collect()
}

fn step_of(parts: Vec<PartState>, contacts: Vec<Contact>) -> Step {
    Step {
        parts,
        contacts,
        ..empty_step()
    }
}

fn zero_targets(body: &Body) -> Vec<Target> {
    vec![
        Target {
            angle: 0.0,
            velocity: 0.0
        };
        body.axis_count()
    ]
}

/// The observation of `doll` against `clip`, with the targets and corrections given.
pub(crate) fn observed(body: &Body, doll: &[PartState], clip: &[PartState]) -> Vec<f32> {
    let step = step_of(doll.to_vec(), Vec::new());
    write(
        body,
        &step,
        &vec![0.0; body.axis_count()],
        clip,
        &zero_targets(body),
    )
}

fn write(body: &Body, now: &Step, last: &[f32], clip: &[PartState], next: &[Target]) -> Vec<f32> {
    let observer = Observer::new(body).expect("an observer");
    let mut out = vec![f32::NAN; observer.size()];
    observer.write(
        &View {
            now,
            last_action: last,
            clip_now: clip,
            clip_next: next,
        },
        &mut out,
    );
    out
}

/// The numbers of the term `name`.
fn term<'a>(layout: &Layout, out: &'a [f32], name: &str) -> &'a [f32] {
    let at = layout
        .observations
        .iter()
        .position(|t| t.name == name)
        .expect("the term is there");
    let start = layout.observation_offsets()[at];
    &out[start..start + layout.observations[at].size as usize]
}

pub(crate) fn near(found: &[f32], expected: &[f32]) {
    assert_eq!(found.len(), expected.len());
    for (a, b) in found.iter().zip(expected) {
        assert!((a - b).abs() < TOLERANCE, "{found:?} is not {expected:?}");
    }
}

fn pelvis(body: &Body) -> usize {
    body.pelvis().expect("a pelvis")
}

fn feet(body: &Body) -> Vec<usize> {
    motion_tasks::parts::with_role(body, Role::Foot)
}

// AC: MP-10.1
#[test]
fn the_observer_writes_as_many_numbers_as_the_layout_has() {
    let body = human();
    let observer = Observer::new(&body).expect("an observer");
    assert_eq!(observer.size(), 183);
    assert_eq!(observer.size(), layout(&body).observation_size());
    let parts = busy(&body);
    let out = observed(&body, &parts, &parts);
    assert!(out.iter().all(|x| x.is_finite()), "{out:?}");
}

// AC: MP-10.1
#[test]
fn a_doll_that_is_the_clip_sees_no_offset_no_turn_and_the_clips_velocity() {
    let body = human();
    let layout = layout(&body);
    let mut parts = busy(&body);
    // Yawed by 90 degrees and moving along +z of the world: that is -x of its own frame.
    parts[pelvis(&body)].rotation = array(about_y(std::f64::consts::FRAC_PI_2));
    parts[pelvis(&body)].velocity = [0.0, 0.0, 2.0];
    let out = observed(&body, &parts, &parts);
    near(term(&layout, &out, "clip_pelvis_offset"), &[0.0; 3]);
    near(
        term(&layout, &out, "clip_pelvis_rotation"),
        &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    );
    near(
        term(&layout, &out, "clip_pelvis_velocity"),
        &[-2.0, 0.0, 0.0],
    );
    near(term(&layout, &out, "pelvis_velocity"), &[-2.0, 0.0, 0.0]);
}

// AC: MP-10.1
#[test]
fn a_doll_behind_and_yawed_sees_the_clip_in_its_own_frame() {
    let body = human();
    let layout = layout(&body);
    let mut doll = busy(&body);
    let mut clip = doll.clone();
    let at = pelvis(&body);
    clip[at].position = [0.0, 1.0, 0.0];
    clip[at].rotation = [0.0, 0.0, 0.0, 1.0];
    doll[at].position = [0.0, 1.0, -0.2];
    doll[at].rotation = array(about_y(std::f64::consts::FRAC_PI_2));
    let out = observed(&body, &doll, &clip);
    // The clip is 0.2 m ahead of the doll along +z; the doll's +z is world +x, so it is on its -x.
    near(term(&layout, &out, "clip_pelvis_offset"), &[-0.2, 0.0, 0.0]);
    // The clip's x axis is the doll's +z; its y axis is the doll's y.
    near(
        term(&layout, &out, "clip_pelvis_rotation"),
        &[0.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    );
}

// AC: MP-10.1
#[test]
fn negating_any_quaternion_changes_nothing() {
    let body = human();
    let (doll, clip) = (
        busy(&body),
        busy(&body).into_iter().rev().collect::<Vec<_>>(),
    );
    let plain = observed(&body, &doll, &clip);
    let negate = |parts: &[PartState]| -> Vec<PartState> {
        parts
            .iter()
            .map(|p| PartState {
                rotation: p.rotation.map(|x| -x),
                ..*p
            })
            .collect()
    };
    near(&observed(&body, &negate(&doll), &clip), &plain);
    near(&observed(&body, &doll, &negate(&clip)), &plain);
}

/// `parts` turned about the vertical axis by `yaw` and moved by `shift`.
pub(crate) fn moved(parts: &[PartState], yaw: f64, shift: DVec3) -> Vec<PartState> {
    let turn = about_y(yaw);
    parts
        .iter()
        .map(|p| PartState {
            position: array3(turn * vec3(p.position) + shift),
            rotation: array(turn * quat(p.rotation)),
            velocity: array3(turn * vec3(p.velocity)),
            angular_velocity: array3(turn * vec3(p.angular_velocity)),
        })
        .collect()
}

// AC: MP-10.1
#[test]
fn turning_and_moving_doll_and_clip_together_changes_nothing() {
    let body = human();
    let doll = busy(&body);
    let mut clip = busy(&body);
    clip[pelvis(&body)].position = [0.3, 1.1, -0.2];
    let plain = observed(&body, &doll, &clip);
    let shift = DVec3::new(12.0, 0.0, -7.5);
    let both = observed(&body, &moved(&doll, 1.1, shift), &moved(&clip, 1.1, shift));
    near(&both, &plain);
}

// AC: MP-10.1
#[test]
fn a_foot_contact_is_one_only_for_a_ground_contact_of_that_foot() {
    let body = human();
    let layout = layout(&body);
    let parts = busy(&body);
    let feet = feet(&body);
    let contact = |part: usize, other: ContactOther| Contact {
        part: u32::try_from(part).expect("a small index"),
        other,
        point: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
        impulse: 1.0,
    };
    let seen = |contacts: Vec<Contact>| {
        let step = step_of(parts.clone(), contacts);
        let out = write(&body, &step, &[0.0; 32], &parts, &zero_targets(&body));
        term(&layout, &out, "foot_contacts").to_vec()
    };
    assert_eq!(seen(Vec::new()), [0.0, 0.0]);
    assert_eq!(
        seen(vec![contact(feet[0], ContactOther::Ground)]),
        [1.0, 0.0]
    );
    assert_eq!(
        seen(vec![contact(feet[1], ContactOther::Ground)]),
        [0.0, 1.0]
    );
    let part_contact = contact(
        feet[0],
        ContactOther::Part(u32::try_from(feet[1]).expect("small")),
    );
    assert_eq!(seen(vec![part_contact]), [0.0, 0.0]);
    let other_part = contact(pelvis(&body), ContactOther::Ground);
    assert_eq!(seen(vec![other_part]), [0.0, 0.0]);
}

// AC: MP-10.1
#[test]
fn the_body_terms_and_the_clip_terms_are_copied_where_the_layout_puts_them() {
    let body = human();
    let layout = layout(&body);
    let parts = busy(&body);
    let axes = body.axis_count();
    let index = |i: usize| f32::from(u16::try_from(i).expect("a small index"));
    let last: Vec<f32> = (0..axes).map(|i| 0.01 * index(i)).collect();
    let next: Vec<Target> = (0..axes)
        .map(|i| Target {
            angle: 0.1 * index(i),
            velocity: -index(i),
        })
        .collect();
    let step = step_of(parts.clone(), Vec::new());
    let out = write(&body, &step, &last, &parts, &next);
    near(term(&layout, &out, "last_action"), &last);
    let angles: Vec<f32> = next.iter().map(|t| t.angle).collect();
    let velocities: Vec<f32> = next.iter().map(|t| t.velocity).collect();
    near(term(&layout, &out, "clip_joint_angles"), &angles);
    near(term(&layout, &out, "clip_joint_velocities"), &velocities);
    // A doll that stands upright sees gravity straight down its own y axis.
    let mut upright = parts;
    upright[pelvis(&body)].rotation = [0.0, 0.0, 0.0, 1.0];
    let out = observed(&body, &upright, &upright);
    near(term(&layout, &out, "gravity"), &[0.0, -1.0, 0.0]);
}

// AC: MP-10.1
#[test]
fn a_relative_turn_of_almost_half_a_circle_is_finite_with_unit_columns() {
    let body = human();
    let layout = layout(&body);
    let doll = busy(&body);
    let mut clip = doll.clone();
    let at = pelvis(&body);
    let almost = 179.9_f64.to_radians();
    let turn = exp(DVec3::new(1.0, 1.0, 0.0).normalize() * almost);
    clip[at].rotation = array(quat(doll[at].rotation) * turn);
    let out = observed(&body, &doll, &clip);
    let rotation = term(&layout, &out, "clip_pelvis_rotation");
    assert!(rotation.iter().all(|x| x.is_finite()), "{rotation:?}");
    for column in rotation.chunks(3) {
        let length = column.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((length - 1.0).abs() < 1e-5, "{column:?}");
    }
}

// AC: MP-10.1
#[test]
fn a_body_without_two_feet_is_refused() {
    let mut body = human();
    let foot = feet(&body)[0];
    body.parts[foot].roles = None;
    let error = Observer::new(&body).expect_err("refused");
    assert!(matches!(error, TaskError::Observe { .. }), "{error}");
    assert!(error.to_string().contains("foot"), "{error}");
}

// AC: MP-10.1
#[test]
fn the_pelvis_spin_and_both_joint_terms_are_found_at_their_place_with_known_values() {
    use crate::imitation_reference::driver_from;
    use motion_tasks::imitation::reference::{moment, targets};

    let body = human();
    let layout = layout(&body);
    let driver = driver_from(None);
    // Step 29 ends at 0.5 s: the walk's own state, whose targets are what its joints do.
    let clip = moment(&driver, &body, driver.end_of(29)).expect("a moment");
    let next = targets(&driver, &body, 29);
    // Yaw the whole body, and spin all of it by a world vector, which no joint feels.
    let spin = DVec3::new(0.3, 0.5, -0.2);
    let mut doll = moved(&clip.parts, 0.9, DVec3::new(1.0, 0.0, 2.0));
    for part in &mut doll {
        part.angular_velocity = array3(vec3(part.angular_velocity) + spin);
    }
    let at = pelvis(&body);
    let step = step_of(doll.clone(), Vec::new());
    let out = write(&body, &step, &[0.0; 32], &doll, &next);
    let angles: Vec<f32> = next.iter().map(|t| t.angle).collect();
    let velocities: Vec<f32> = next.iter().map(|t| t.velocity).collect();
    assert!(
        angles
            .iter()
            .zip(&velocities)
            .any(|(a, v)| (a - v).abs() > 0.1),
        "angles and velocities must differ, or a swap goes unseen"
    );
    near(term(&layout, &out, "joint_angles"), &angles);
    near(term(&layout, &out, "joint_velocities"), &velocities);
    let world = vec3(doll[at].angular_velocity);
    let own = quat(doll[at].rotation).inverse() * world;
    near(term(&layout, &out, "pelvis_angular_velocity"), &array3(own));
}
