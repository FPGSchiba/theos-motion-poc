//! The strike detector against a plain search, and against rounding (task 5). Everything is
//! synthetic: random episodes from a small generator with fixed seeds.
//!
//! The oracle is written from the text of `docs/contracts/strikes.md` alone and reads the raw
//! records. The random velocities are whole numbers along one axis relative to the pelvis, and
//! the places are multiples of 0.25 m turned by rotations without rounding, so that the oracle
//! compares exact numbers.

use motion_formats::body::Role;
use motion_formats::episode::{EndReason, Header, Step};
use motion_formats::strike::{self, Attempt, Detection, Strikes};
use motion_metrics::{DETECTION, Episode, report};

use crate::support::{episode, ground_contact, index, steps, two_handed};

/// `SplitMix64`, so that the tests need no crate for random numbers.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let a = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let b = (a ^ (a >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        b ^ (b >> 31)
    }

    /// A number from 0 to `end - 1`.
    fn below(&mut self, end: u32) -> u32 {
        u32::try_from(self.next() % u64::from(end)).expect("below a u32")
    }

    fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
        let count = u32::try_from(choices.len()).expect("few choices");
        choices[usize::try_from(self.below(count)).expect("small")]
    }

    /// A number from -1 to 1 with many digits.
    fn fraction(&mut self) -> f32 {
        let bits = u16::try_from(self.next() >> 48).expect("16 bits");
        (f32::from(bits) / 65535.0).mul_add(2.0, -1.0)
    }

    fn vector(&mut self) -> [f32; 3] {
        [self.fraction(), self.fraction(), self.fraction()]
    }
}

/// One strike as the oracle sees it: attempt, part, step.
type Found = (Option<u32>, String, u32);

fn found(strikes: &Strikes) -> Vec<Found> {
    strikes
        .strikes
        .iter()
        .map(|s| (s.attempt, s.part.clone(), s.step))
        .collect()
}

/// The steps before the first one in which the trunk lies on the ground. The pelvis of these
/// episodes never sinks, so that is the only fall.
fn standing(episode: &Episode) -> &[Step] {
    let trunk = ["pelvis", "chest", "head"].map(|name| u32::try_from(index(name)).expect("few"));
    let steps = episode.steps();
    let end = steps
        .iter()
        .position(|step| step.contacts.iter().any(|c| trunk.contains(&c.part)))
        .unwrap_or(steps.len());
    &steps[..end]
}

/// `v` turned by the unit quaternion `[x, y, z, w]`: v + 2w(q × v) + 2q × (q × v).
fn turn(q: [f32; 4], v: [f64; 3]) -> [f64; 3] {
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let axis = [f64::from(q[0]), f64::from(q[1]), f64::from(q[2])];
    let once = cross(axis, v);
    let twice = cross(axis, once);
    [0, 1, 2].map(|i| v[i] + 2.0 * f64::from(q[3]) * once[i] + 2.0 * twice[i])
}

/// The square of the speed of the part `tip` relative to the pelvis, when its limb extends.
fn extending(header: &Header, step: &Step, tip: &str) -> Option<f64> {
    let body = &header.body;
    let is_end = |name: &str| {
        body.parts.iter().any(|part| {
            let roles = part.roles.as_deref().unwrap_or_default();
            part.name == name && (roles.contains(&Role::Chest) || roles.contains(&Role::Pelvis))
        })
    };
    let place = |name: &str| {
        body.parts
            .iter()
            .position(|p| p.name == name)
            .expect("known")
    };
    let up = |name: &str| body.joints.iter().find(|j| j.child == name).expect("held");
    let mut joint = up(tip);
    while !is_end(&joint.parent) {
        joint = up(&joint.parent);
    }
    let top = place(&joint.child);
    let state = &step.parts[top];
    let rest = body.parts[top].position;
    let arm = turn(
        state.rotation,
        [0, 1, 2].map(|i| f64::from(joint.anchor[i]) - f64::from(rest[i])),
    );
    let (tip, pelvis) = (&step.parts[place(tip)], &step.parts[place("pelvis")]);
    let mut along = 0.0;
    let mut square = 0.0;
    for (i, arm) in arm.iter().enumerate() {
        let velocity = f64::from(tip.velocity[i]) - f64::from(pelvis.velocity[i]);
        let shoulder = f64::from(state.position[i]) + arm;
        along += velocity * (f64::from(tip.position[i]) - shoulder);
        square += velocity * velocity;
    }
    (along > 0.0).then_some(square)
}

/// The steps that count for `tip`, each with the square of its speed.
fn counting(episode: &Episode, tip: &str, window: u32) -> Vec<(u32, f64)> {
    standing(episode)
        .iter()
        .filter(|step| step.step >= window)
        .filter_map(|step| Some((step.step, extending(episode.header(), step, tip)?)))
        .collect()
}

/// The strikes of a search: the counting steps that are fast enough and the highest of all within
/// `min_gap`; the earliest wins a tie.
fn searched(episode: &Episode, detection: &Detection) -> Vec<Found> {
    let least = f64::from(detection.min_speed) * f64::from(detection.min_speed);
    let mut all = Vec::new();
    for tip in ["hand", "back_hand"] {
        let steps = counting(episode, tip, detection.window);
        for &(n, speed) in &steps {
            let beaten = steps.iter().any(|&(other, theirs)| {
                n.abs_diff(other) <= detection.min_gap
                    && (theirs > speed || (theirs >= speed && other < n))
            });
            if speed >= least && !beaten {
                all.push((None, tip.to_owned(), n));
            }
        }
    }
    all.sort_by_key(|(_, tip, n)| (*n, tip != "hand"));
    all
}

/// The strikes of `attempts`: the highest counting step of each range, the earliest of equals.
fn attempted(episode: &Episode, detection: &Detection, attempts: &[Attempt]) -> Vec<Found> {
    let mut all = Vec::new();
    for (attempt, number) in attempts.iter().zip(0_u32..) {
        let mut best: Option<(u32, f64)> = None;
        for (n, speed) in counting(episode, &attempt.part, detection.window) {
            let inside = n >= attempt.first_step && n <= attempt.last_step;
            if inside && best.is_none_or(|(_, top)| speed > top) {
                best = Some((n, speed));
            }
        }
        if let Some((n, _)) = best {
            all.push((Some(number), attempt.part.clone(), n));
        }
    }
    all
}

/// Moves the parts of `step` at random; the numbers stay exact.
fn shake(random: &mut Random, header: &Header, step: &mut Step) {
    let pelvis = [0; 3].map(|_| random.pick(&[-2.0, 0.0, 1.0]));
    step.parts[index("pelvis")].velocity = pelvis;
    for (tip, top, outwards) in [("hand", "arm", 1.0), ("back_hand", "back_hand", -1.0)] {
        let place = |name: &str| header.body.part_index(name).expect("a part");
        let (tip, top) = (place(tip), place(top));
        let speed = random.pick(&[-7.0, -3.0, 0.0, 1.0, 3.0, 3.0, 5.0, 5.0, 7.0]);
        let axis = random.pick(&[0, 0, 0, 1, 2]);
        step.parts[tip].velocity = pelvis;
        step.parts[tip].velocity[axis] += outwards * speed;
        if random.below(3) == 0 {
            // A turn by nothing, by half a turn, and one that swaps the axes round.
            step.parts[top].rotation = random.pick(&[
                [0.0, 0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.5, 0.5, 0.5, 0.5],
            ]);
            for i in 0..3 {
                step.parts[top].position[i] += random.pick(&[-0.25, 0.0, 0.25]);
                step.parts[tip].position[i] += random.pick(&[-0.75, -0.25, 0.0, 0.25]);
            }
        }
    }
    if random.below(10) == 0 {
        step.contacts.push(ground_contact("left_foot", [0.0; 3]));
    }
}

fn random_episode(random: &mut Random) -> Episode {
    let header = two_handed();
    let count = random.pick(&[0, 3, 20, 60, 120]) + random.below(20);
    let count = count.min(120);
    let mut steps = steps(&header, count, |_, _| {});
    for step in &mut steps {
        shake(random, &header, step);
    }
    if count > 0 && random.below(3) == 0 {
        let at = usize::try_from(random.below(count)).expect("small");
        let part = random.pick(&["pelvis", "chest", "head"]);
        steps[at].contacts.push(ground_contact(part, [0.0; 3]));
    }
    let reason = random.pick(&[EndReason::Finished, EndReason::Fell]);
    Episode::new(header, steps, reason).expect("a valid episode")
}

fn random_detection(random: &mut Random) -> Detection {
    Detection {
        min_speed: random.pick(&[0.0, 1.0, 3.0, 5.0]),
        min_gap: random.pick(&[0, 1, 2, 5, 15, u32::MAX]),
        window: random.pick(&[1, 2, 6, 6, 30]),
    }
}

/// Attempts that start inside the episode of `count` steps, so that most of them overlap steps
/// that could count.
fn random_attempts(random: &mut Random, count: u32) -> Vec<Attempt> {
    (0..random.below(6))
        .map(|_| {
            let first_step = random.below(count.max(1));
            let last_step = random.pick(&[0, 1, 5, 20, u32::MAX]);
            Attempt {
                part: random.pick(&["hand", "back_hand"]).to_owned(),
                first_step,
                last_step: first_step.saturating_add(last_step),
            }
        })
        .collect()
}

/// How many of the random reports have what the oracle is there for.
#[derive(Debug, Default)]
struct Seen {
    empty: u32,
    falls: u32,
    several: u32,
    ties: u32,
    misses: u32,
    shared_steps: u32,
    attempt_ties: u32,
}

/// Whether a strike in `strikes` won only because it is earlier than an equal step.
fn has_tie(episode: &Episode, detection: &Detection, strikes: &[Found]) -> bool {
    strikes.iter().any(|(_, tip, n)| {
        let steps = counting(episode, tip, detection.window);
        let square = |at: u32| {
            steps
                .iter()
                .find(|(m, _)| *m == at)
                .map(|(_, s)| s.to_bits())
        };
        steps.iter().any(|&(m, speed)| {
            m > *n && m - n <= detection.min_gap && Some(speed.to_bits()) == square(*n)
        })
    })
}

/// Whether an attempt found a step that an equal one later in its range could have been.
fn has_attempt_tie(
    episode: &Episode,
    detection: &Detection,
    attempts: &[Attempt],
    strikes: &[Found],
) -> bool {
    strikes.iter().any(|(number, tip, n)| {
        let Some(attempt) = number.and_then(|i| attempts.get(usize::try_from(i).ok()?)) else {
            return false;
        };
        let steps = counting(episode, tip, detection.window);
        let square = steps.iter().find(|(m, _)| m == n).map(|(_, s)| s.to_bits());
        steps
            .iter()
            .any(|&(m, speed)| m > *n && m <= attempt.last_step && Some(speed.to_bits()) == square)
    })
}

// AC: MP-07.2
#[test]
fn random_episodes_give_what_a_plain_search_finds() {
    let mut random = Random(7);
    let mut seen = Seen::default();
    for round in 0..200 {
        let episode = random_episode(&mut random);
        let detection = random_detection(&mut random);
        let count = u32::try_from(episode.steps().len()).expect("few steps");
        let attempts = (round % 2 == 1).then(|| random_attempts(&mut random, count));
        let expected = match &attempts {
            Some(attempts) => attempted(&episode, &detection, attempts),
            None => searched(&episode, &detection),
        };
        let strikes = report(&episode, "random.episode", &detection, attempts.as_deref())
            .expect("a valid report");
        assert_eq!(found(&strikes), expected, "round {round}: {detection:?}");
        assert!(strike::validate(&strikes).is_ok(), "round {round}");

        seen.empty += u32::from(episode.steps().is_empty());
        seen.falls += u32::from(standing(&episode).len() < episode.steps().len());
        seen.several += u32::from(expected.len() > 1);
        if let Some(attempts) = &attempts {
            seen.misses += u32::from(expected.len() < attempts.len());
            seen.attempt_ties +=
                u32::from(has_attempt_tie(&episode, &detection, attempts, &expected));
        } else {
            seen.ties += u32::from(has_tie(&episode, &detection, &expected));
            let shared = expected.windows(2).any(|pair| pair[0].2 == pair[1].2);
            seen.shared_steps += u32::from(shared);
        }
    }
    assert!(
        seen.empty >= 3
            && seen.falls >= 20
            && seen.several >= 50
            && seen.ties >= 20
            && seen.misses >= 20
            && seen.shared_steps >= 5
            && seen.attempt_ties >= 10,
        "the random episodes are too tame: {seen:?}"
    );
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

// AC: MP-07.2
#[test]
fn a_velocity_almost_at_right_angles_never_gives_a_refused_report() {
    const COUNT: u32 = 2000;
    let attempts: Vec<Attempt> = (6..COUNT)
        .map(|n| Attempt {
            part: "hand".to_owned(),
            first_step: n,
            last_step: n,
        })
        .collect();
    let episode = episode(COUNT, |n, step| {
        let mut random = Random(u64::from(n));
        let (d, e) = (random.vector(), random.vector());
        // Any vector times `d` is at right angles to `d`, but for the rounding.
        let velocity = [
            d[1] * e[2] - d[2] * e[1],
            d[2] * e[0] - d[0] * e[2],
            d[0] * e[1] - d[1] * e[0],
        ];
        let pelvis = random.vector();
        step.parts[index("pelvis")].velocity = pelvis;
        let hand = &mut step.parts[index("hand")];
        hand.velocity = add(velocity, pelvis);
        hand.position = add([0.25, 1.5, 0.0], d);
    });
    let strikes =
        report(&episode, "right.episode", &DETECTION, Some(&attempts)).expect("a valid report");
    // About half of them extend by a hair.
    let share = strikes.strikes.len() * 100 / attempts.len();
    assert!((30..=70).contains(&share), "{share} %");
}

// AC: MP-07.2
#[test]
fn a_speed_within_one_rounding_step_of_min_speed_never_gives_a_refused_report() {
    const COUNT: u32 = 2000;
    // From 2048 m/s on, one step of `f32` is more than the tolerance of the format.
    for min_speed in [0.1_f32, 3.0, 3000.0, 50_000.0] {
        let detection = Detection {
            min_speed,
            min_gap: 0,
            window: 1,
        };
        let episode = episode(COUNT, |n, step| {
            let mut random = Random(u64::from(n));
            let speed = random.pick(&[min_speed.next_down(), min_speed, min_speed.next_up()]);
            let [x, y, z] = random.vector();
            let x = x.abs() + 0.01;
            let length = (x * x + y * y + z * z).sqrt();
            // With a moving pelvis the relative velocity itself is rounded, too.
            let pelvis = random.vector();
            step.parts[index("pelvis")].velocity = pelvis;
            let velocity = [x, y, z].map(|v| v / length * speed);
            step.parts[index("hand")].velocity = add(velocity, pelvis);
        });
        let strikes = report(&episode, "slow.episode", &detection, None).expect("a valid report");
        let share = strikes.strikes.len() * 100 / episode.steps().len();
        assert!((20..=80).contains(&share), "{share} % at {min_speed}");
    }
}

// AC: MP-07.2
#[test]
fn the_least_speed_is_exact() {
    let count_at = |speed: f32| {
        let episode = episode(20, |n, step| {
            if n == 10 {
                step.parts[index("hand")].velocity = [speed, 0.0, 0.0];
            }
        });
        let strikes = report(&episode, "least.episode", &DETECTION, None).expect("valid");
        strikes.strikes.len()
    };
    assert_eq!(count_at(3.0_f32.next_down()), 0);
    assert_eq!(count_at(3.0), 1);
}
