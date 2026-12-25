//! Tests that need what the bench keeps to itself.

use motion_formats::body::Body;

use super::crowd::Crowd;
use crate::settings::standard;

/// Steps of the fall, 5 s.
const FALL_STEPS: u32 = 300;
/// The chest of a doll that stands is above this, in m; one that lies is below it.
const FALLEN_CHEST: f32 = 0.6;
/// The lowest a chest may be: the bumps are 5 cm deep.
const LOWEST_CHEST: f32 = -0.1;

fn human() -> Body {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bodies/human.body.ron");
    let text = std::fs::read_to_string(&path).expect("the human body file");
    motion_formats::body::load(&text).expect("a valid body")
}

#[test]
fn the_dolls_fall_and_lie_on_the_bumps() {
    let body = human();
    let mut crowd = Crowd::new(&body, 9, &standard()).expect("a crowd");
    for step in 0..FALL_STEPS {
        crowd.step(step == 0);
    }
    let heights = crowd.chest_heights(&body);
    for (doll, &height) in heights.iter().enumerate() {
        assert!(
            (LOWEST_CHEST..FALLEN_CHEST).contains(&height),
            "doll {doll}: the chest is at {height} m"
        );
    }
    let gaps = crowd.joint_gaps();
    assert_eq!(gaps.len(), 9);
    assert!(gaps.iter().all(|gap| !gap.is_nan()), "{gaps:?}");
}

/// After the first step the chest moves along its push at least this fast, in m/s. The push of
/// 40 N·s gives 0.88 to 1.03 m/s with the joints pulling on the chest.
const PUSHED_AT_LEAST: f32 = 0.7;
/// ... and across its push at most this fast, in m/s.
const OFF_PUSH_AT_MOST: f32 = 0.25;

#[test]
fn the_first_step_pushes_every_chest_in_its_direction() {
    let body = human();
    let mut crowd = Crowd::new(&body, 9, &standard()).expect("a crowd");
    crowd.step(true);
    for (k, velocity) in crowd.chest_velocities(&body).iter().enumerate() {
        let k = u32::try_from(k).expect("a small index");
        let [dx, dz] = Crowd::push_direction(k);
        let along = velocity[0] * dx + velocity[2] * dz;
        let across = velocity[0] * -dz + velocity[2] * dx;
        assert!(
            along >= PUSHED_AT_LEAST,
            "doll {k}: {along} m/s along its push"
        );
        assert!(
            across.abs() <= OFF_PUSH_AT_MOST,
            "doll {k}: {across} m/s across it"
        );
    }
}
