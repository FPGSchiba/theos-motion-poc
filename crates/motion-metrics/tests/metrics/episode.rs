//! Tests of `Episode` and of the search for broken episodes (task 1).

use motion_formats::FormatError;
use motion_formats::episode::{EndReason, EpisodeReader, EpisodeWriter, Header, Step};
use motion_metrics::{BrokenAt, Episode, first_broken};

use crate::support::{episode, episode_with, ground_contact, header, steps};

fn bytes(header: &Header, steps: &[Step], reason: EndReason) -> Vec<u8> {
    let mut writer = EpisodeWriter::new(Vec::new(), header).expect("the header is valid");
    for step in steps {
        writer.step(step).expect("the step is valid");
    }
    writer.finish(reason).expect("the end is written")
}

fn read(bytes: &[u8]) -> Result<Episode, FormatError> {
    Episode::read(EpisodeReader::new(bytes)?)
}

// AC: MP-07.1
#[test]
fn a_read_episode_equals_a_collected_one() {
    let header = header();
    let collected = steps(&header, 4, |n, step| {
        step.rewards[0] = f32::from(u8::try_from(n).expect("few steps"));
    });
    let stream = bytes(&header, &collected, EndReason::Fell);

    let read = read(&stream).expect("the stream is whole");
    let built = Episode::new(header, collected, EndReason::Fell).expect("the parts are valid");

    assert_eq!(read, built);
    assert_eq!(built.end().steps, 4);
    assert_eq!(built.end().reason, EndReason::Fell);
    assert_eq!(built.steps().len(), 4);
}

// AC: MP-07.1
#[test]
fn a_stream_cut_before_its_end_is_incomplete() {
    let header = header();
    let stream = bytes(&header, &steps(&header, 3, |_, _| {}), EndReason::Finished);
    for cut in [1, 20, stream.len() / 2] {
        let result = read(&stream[..stream.len() - cut]);
        assert!(
            matches!(result, Err(FormatError::Incomplete { .. })),
            "cut {cut}: {result:?}"
        );
    }
}

// AC: MP-07.1
#[test]
fn collected_steps_must_fit_the_header() {
    let header = header();
    let wrong_number = steps(&header, 3, |n, step| step.step = n + 1);
    let one_part_short = steps(&header, 3, |n, step| {
        if n == 1 {
            step.parts.pop();
        }
    });
    let bad_header = Header {
        controller: String::new(),
        ..header.clone()
    };

    for (header, steps) in [
        (header.clone(), wrong_number),
        (header.clone(), one_part_short),
        (bad_header, Vec::new()),
    ] {
        let result = Episode::new(header, steps, EndReason::Finished);
        assert!(matches!(result, Err(FormatError::Invalid(_))), "{result:?}");
    }
}

// AC: MP-07.1
#[test]
fn an_episode_of_no_steps_is_accepted() {
    let episode = episode(0, |_, _| {});
    assert_eq!(episode.steps().len(), 0);
    assert_eq!(episode.end().steps, 0);
    assert_eq!(first_broken(&episode), None);
}

#[test]
fn broken_at_is_written_for_a_message() {
    assert_eq!(BrokenAt::Start.to_string(), "the start");
    assert_eq!(BrokenAt::Step(3).to_string(), "step 3");
}

// AC: MP-07.1
#[test]
fn a_whole_walker_at_rest_is_not_broken() {
    assert_eq!(first_broken(&episode(5, |_, _| {})), None);
}

// AC: MP-07.1
#[test]
fn a_nan_in_the_start_is_broken_at_the_start() {
    let mut header = header();
    header.start[2].position[1] = f32::NAN;
    let episode = episode_with(header, 3, EndReason::Finished, |_, _| {});
    assert_eq!(first_broken(&episode), Some(BrokenAt::Start));
}

type Poison = fn(&mut Step, f32);

/// Every number a metric reads, each as a way to poison it.
fn poisons() -> Vec<(&'static str, Poison)> {
    vec![
        ("position", |s, v| s.parts[3].position[2] = v),
        ("rotation", |s, v| s.parts[3].rotation[0] = v),
        ("velocity", |s, v| s.parts[3].velocity[1] = v),
        ("angular_velocity", |s, v| {
            s.parts[3].angular_velocity[0] = v;
        }),
        ("last part", |s, v| {
            let last = s.parts.len() - 1;
            s.parts[last].velocity[2] = v;
        }),
        ("second contact", |s, v| {
            s.contacts.push(ground_contact("hand", [0.0; 3]));
            s.contacts.push(ground_contact("hand", [0.0, v, 0.0]));
        }),
        ("force", |s, v| s.helper.force[1] = v),
        ("torque", |s, v| s.helper.torque[2] = v),
        ("point", |s, v| {
            s.contacts.push(ground_contact("hand", [v, 0.0, 0.0]));
        }),
        ("normal", |s, v| {
            let mut contact = ground_contact("hand", [0.0; 3]);
            contact.normal[1] = v;
            s.contacts.push(contact);
        }),
        ("impulse", |s, v| {
            let mut contact = ground_contact("hand", [0.0; 3]);
            contact.impulse = v;
            s.contacts.push(contact);
        }),
    ]
}

// AC: MP-07.1
#[test]
fn a_nan_or_infinity_in_the_last_step_names_that_step() {
    for (what, poison) in poisons() {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let episode = episode(4, |n, step| {
                if n == 3 {
                    poison(step, value);
                }
            });
            assert_eq!(
                first_broken(&episode),
                Some(BrokenAt::Step(3)),
                "{what} = {value}"
            );
        }
    }
}

// AC: MP-07.1
#[test]
fn the_first_of_two_broken_steps_is_named() {
    let episode = episode(5, |n, step| {
        if n == 2 || n == 4 {
            step.helper.force[0] = f32::NAN;
        }
    });
    assert_eq!(first_broken(&episode), Some(BrokenAt::Step(2)));
}

// AC: MP-07.1
#[test]
fn the_start_is_named_before_a_step() {
    let mut header = header();
    header.start[0].velocity[0] = f32::INFINITY;
    let episode = episode_with(header, 3, EndReason::Finished, |_, step| {
        step.helper.force[0] = f32::NAN;
    });
    assert_eq!(first_broken(&episode), Some(BrokenAt::Start));
}

// AC: MP-07.1
#[test]
fn a_rotation_must_be_near_unit_length() {
    let with_rotation = |rotation: [f32; 4]| {
        episode(2, |n, step| {
            if n == 1 {
                step.parts[0].rotation = rotation;
            }
        })
    };
    assert_eq!(
        first_broken(&with_rotation([0.0; 4])),
        Some(BrokenAt::Step(1))
    );
    assert_eq!(
        first_broken(&with_rotation([0.0, 0.0, 0.0, 1.02])),
        Some(BrokenAt::Step(1))
    );
    assert_eq!(first_broken(&with_rotation([0.0, 0.0, 0.0, 1.005])), None);
}

// AC: MP-07.1
#[test]
fn a_rotation_of_the_start_is_checked_too() {
    let mut header = header();
    header.start[1].rotation = [0.0; 4];
    let episode = episode_with(header, 1, EndReason::Finished, |_, _| {});
    assert_eq!(first_broken(&episode), Some(BrokenAt::Start));
}

// AC: MP-07.1
#[test]
fn a_nan_in_targets_or_rewards_is_not_broken() {
    let episode = episode(3, |_, step| {
        step.targets[0].angle = f32::NAN;
        step.targets[1].velocity = f32::INFINITY;
        step.rewards[0] = f32::NAN;
    });
    assert_eq!(first_broken(&episode), None);
}
