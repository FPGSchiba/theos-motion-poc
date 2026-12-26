//! The delay queue: targets come back after a whole number of steps.

use motion_tasks::delay::Delay;

// AC: MP-09.1
#[test]
fn no_delay_returns_the_targets_at_once() {
    let mut delay = Delay::new(0, 2);
    assert_eq!(delay.push(&[1.0, 2.0]), &[1.0, 2.0]);
    assert_eq!(delay.push(&[3.0, 4.0]), &[3.0, 4.0]);
}

// AC: MP-09.1
#[test]
fn two_steps_of_delay_return_zeros_first_then_the_old_targets() {
    let mut delay = Delay::new(2, 2);
    assert_eq!(delay.push(&[1.0, 1.5]), &[0.0, 0.0]);
    assert_eq!(delay.push(&[2.0, 2.5]), &[0.0, 0.0]);
    assert_eq!(delay.push(&[3.0, 3.5]), &[1.0, 1.5]);
    assert_eq!(delay.push(&[4.0, 4.5]), &[2.0, 2.5]);
    assert_eq!(delay.push(&[5.0, 5.5]), &[3.0, 3.5]);
}
