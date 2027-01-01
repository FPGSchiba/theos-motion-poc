//! What the inputs hold once they are accepted.

use motion_formats::results;

use crate::support::results::Files;

#[test]
fn the_synthetic_files_are_valid_results() {
    let files = Files::valid();
    let three = [&files.r1, &files.r2, &files.r3];
    for file in three.into_iter().chain(&files.look) {
        results::validate(file).unwrap();
    }
}

// AC: MP-11.1
#[test]
fn accepted_inputs_give_back_their_files() {
    let inputs = Files::valid().inputs().unwrap();
    assert_eq!(inputs.sides().r1().file, "r1.json");
    assert_eq!(inputs.sides().r3().file, "r3.json");
    assert_eq!(inputs.r2().file, "r2.json");
    assert_eq!(inputs.look().unwrap().file, "look.json");
    assert_eq!(inputs.sides().physics().rapier_version, "0.36.1");

    let mut files = Files::valid();
    files.look = None;
    assert!(files.inputs().unwrap().look().is_none());
}

// AC: MP-11.1
#[test]
fn the_seeds_of_all_files_are_sorted_and_listed_once() {
    let inputs = Files::valid().inputs().unwrap();
    assert_eq!(inputs.seeds(), [0, 1, 3, 8, 70, 71, 90]);
}

// AC: MP-11.1
#[test]
fn a_dirty_file_is_allowed() {
    let mut files = Files::valid();
    files.r1.dirty = true;
    assert!(files.inputs().is_ok());
}
