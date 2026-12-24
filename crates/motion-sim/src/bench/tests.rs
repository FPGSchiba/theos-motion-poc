//! Tests that need what the bench keeps to itself.

use motion_formats::body::Body;

use super::crowd::Crowd;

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
    let mut crowd = Crowd::new(&body, 9).expect("a crowd");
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
