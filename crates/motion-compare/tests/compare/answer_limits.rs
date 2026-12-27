//! That the limits which `answer.md` names, and those it rounds against, are those of the rules.

use motion_compare::table;
use motion_formats::results::Results;

use crate::answer_page::{judged, page, part};
use crate::support::change::{BUMPS, GENERATED, PUNCHES, Point, SHOVES, WALKS, set};
use crate::support::results::Files;

/// The number that stands before `after`.
fn number_before(text: &str, after: &str) -> f64 {
    let (before, _) = text.split_once(after).unwrap();
    let word = before.rsplit([' ', '(']).next().unwrap();
    word.parse().unwrap()
}

/// The start of a measure and what tells its value from others of the same measure.
type Row = (&'static str, &'static str);

/// Asserts that the verdict changes between `inside` and `outside`, two numbers next to each
/// other, and that the page shows them as different ones.
fn assert_limit(
    row: Row,
    results: fn(&mut Files) -> &mut Results,
    (name, point): (&str, Point<'_>),
    [inside, outside]: [f64; 2],
) {
    let at = |value: f64| {
        judged(
            &page(|files| set(results(files), name, point, value)),
            row.0,
            row.1,
        )
    };
    let (inside, outside) = (at(inside), at(outside));
    assert_eq!(inside.1, "pass", "{name} {}", inside.0);
    assert_eq!(outside.1, "fail", "{name} {}", outside.0);
    assert_ne!(inside.0, outside.0, "{name} looks like its limit");
}

// AC: MP-11.2
#[test]
fn the_limits_in_the_text_are_those_of_the_rules() {
    let valid = page(|_| {});
    let text = |name: &str| part(&valid, name).1;

    let needed = number_before(&text("Learns"), " needed)");
    assert_limit(
        ("shove episodes", "episodes"),
        |files| &mut files.r2,
        ("survived", &[]),
        [needed, needed.next_down()],
    );
    let below = number_before(&text("Follows"), " cm needed)");
    assert_limit(
        ("Mean joint", "cm"),
        |files| &mut files.r3,
        ("joint_error", WALKS),
        [below.next_down(), below],
    );
    let below = number_before(&text("Follows"), " mm needed)");
    assert_limit(
        ("Planted foot", "mm"),
        |files| &mut files.r3,
        ("foot_sliding", WALKS),
        [below.next_down(), below],
    );
    let most = number_before(&text("Survives"), "), 1 in");
    assert_limit(
        ("Falls", "per minute"),
        |files| &mut files.r3,
        ("falls_per_minute", GENERATED),
        [most, most.next_up()],
    );
    assert!(text("Survives").contains("0 on the fixed scenes with shoves (none allowed)"));
    assert_limit(
        ("Falls", "fixed scenes"),
        |files| &mut files.r3,
        ("falls", SHOVES),
        [0.0, 0.0_f64.next_up()],
    );
    let most = number_before(&text("Needs"), " % needed)");
    assert_limit(
        ("Helper share on", "%"),
        |files| &mut files.r3,
        ("helper_share", BUMPS),
        [most, most.next_up()],
    );
}

// AC: MP-11.2
#[test]
fn every_limit_between_the_grades_of_r1_counts_for_the_rounding() {
    let cases: [(usize, &str, &[f64]); 3] = [
        (0, "best_helper_share", &[70.0, 90.0]),
        (1, "peak_limb_speed_spread", &[1.0, 3.0, 12.0, 20.0]),
        (2, "peak_limb_speed_share", &[50.0, 80.0]),
    ];
    for (entry, name, limits) in cases {
        for &limit in limits {
            let at = |value: f64| {
                let page = page(|files| {
                    if name == "best_helper_share" {
                        set(&mut files.r1, name, &[], value);
                        // R3 names the share it was measured against.
                        set(&mut files.r3, "r1_best_helper_share", &[], value);
                    } else {
                        set(&mut files.r1, name, PUNCHES, value);
                    }
                });
                judged(&page, table()[entry].measure, "%")
            };
            let (below, above) = (at(limit - 0.001), at(limit + 0.001));
            assert_ne!(below.1, above.1, "{limit} is no limit of {name}");
            assert_eq!(below.0, format!("{:.3} %", limit - 0.001));
            assert_eq!(above.0, format!("{:.3} %", limit + 0.001));
            assert_eq!(at(limit).0, format!("{limit:.1} %"));
        }
    }
}

// AC: MP-11.2
#[test]
fn a_share_near_its_limit_shows_both_with_the_same_digits() {
    // Half of 60.895 is 30.4475. With one digit, both would be 30.4.
    let page = page(|files| {
        set(&mut files.r1, "best_helper_share", &[], 60.895);
        set(&mut files.r3, "r1_best_helper_share", &[], 60.895);
        set(&mut files.r3, "helper_share", BUMPS, 30.43);
    });
    let (answer, measures) = part(&page, "Needs");
    assert_eq!(answer, "yes");
    assert_eq!(
        measures,
        "the helper carries 30.43 % of the body's weight on bumps, against 60.9 % without learning \
         (at most 30.45 % needed)"
    );
}
