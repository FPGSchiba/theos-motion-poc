//! The pushes of a step (§5.4). The scenes are synthetic.

use motion_drive::Shoves;
use motion_formats::scene::Shove;

use crate::synthetic::{human, walk_scene};

fn shove(part: &str, start_step: u32, steps: u32, force: [f32; 3]) -> Shove {
    Shove {
        part: part.to_owned(),
        start_step,
        steps,
        force,
    }
}

fn pushes(shoves: &[Shove], yaw: f32, step: u32) -> Vec<(usize, [f32; 3])> {
    let mut scene = walk_scene();
    scene.start.yaw = yaw;
    scene.shoves = Some(shoves.to_vec());
    let body = human();
    let all = Shoves::new(&scene, &body).expect("the parts are there");
    all.in_step(step).map(|p| (p.part, p.force)).collect()
}

fn none() -> Vec<(usize, [f32; 3])> {
    Vec::new()
}

fn index(part: &str) -> usize {
    human()
        .parts
        .iter()
        .position(|p| p.name == part)
        .expect("a part of the human")
}

// AC: MP-08.3
#[test]
fn a_shove_pushes_in_its_steps_only_with_the_force_of_the_scene() {
    let chest = index("chest");
    let list = [shove("chest", 120, 6, [10.0, 20.0, 30.0])];
    for yaw in [0.0, 1.0] {
        for step in 120..=125 {
            assert_eq!(
                pushes(&list, yaw, step),
                vec![(chest, [10.0, 20.0, 30.0])],
                "{step}"
            );
        }
        assert_eq!(pushes(&list, yaw, 119), none());
        assert_eq!(pushes(&list, yaw, 126), none());
    }
}

// AC: MP-08.3
#[test]
fn shoves_that_overlap_are_both_given() {
    let list = [
        shove("chest", 10, 5, [1.0, 0.0, 0.0]),
        shove("head", 12, 5, [0.0, 2.0, 0.0]),
        shove("chest", 13, 1, [0.0, 0.0, 3.0]),
    ];
    let (chest, head) = (index("chest"), index("head"));
    assert_eq!(pushes(&list, 0.0, 11).len(), 1);
    assert_eq!(
        pushes(&list, 0.0, 13),
        vec![
            (chest, [1.0, 0.0, 0.0]),
            (head, [0.0, 2.0, 0.0]),
            (chest, [0.0, 0.0, 3.0])
        ]
    );
    assert_eq!(pushes(&list, 0.0, 15), vec![(head, [0.0, 2.0, 0.0])]);
}

// AC: MP-08.3
#[test]
fn a_shove_past_the_end_of_the_scene_or_of_u32_does_not_overflow() {
    let past = [shove("chest", 590, 100, [1.0; 3])];
    assert_eq!(pushes(&past, 0.0, 599).len(), 1);
    assert_eq!(pushes(&past, 0.0, 689).len(), 1);

    let huge = [shove("chest", u32::MAX - 2, 10, [1.0; 3])];
    assert_eq!(pushes(&huge, 0.0, u32::MAX - 3), none());
    assert_eq!(pushes(&huge, 0.0, u32::MAX - 2).len(), 1);
    assert_eq!(pushes(&huge, 0.0, u32::MAX).len(), 1);

    let empty = [shove("chest", 5, 0, [1.0; 3])];
    assert_eq!(pushes(&empty, 0.0, 5), none());
}

#[test]
fn a_scene_without_shoves_pushes_nothing() {
    let scene = walk_scene();
    let all = Shoves::new(&scene, &human()).expect("no shoves");
    assert!(all.in_step(0).next().is_none());
}

#[test]
fn a_part_the_body_lacks_is_refused_by_name() {
    let mut scene = walk_scene();
    scene.shoves = Some(vec![shove("tail", 0, 1, [1.0; 3])]);
    let error = Shoves::new(&scene, &human()).expect_err("an error");
    assert!(error.to_string().contains("tail"), "{error}");
}
