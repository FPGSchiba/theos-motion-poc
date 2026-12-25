//! The fixed scenes with the real clips (`motion fetch-clips`). The data folder is `MOTION_DATA`, or
//! `data` in the repository. Run them with `cargo nextest run --run-ignored only real::`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use motion_clips::part_states;
use motion_clips::rotation::{angle, quat};
use motion_drive::episode::{self, Setup};
use motion_drive::{Stage, Track};
use motion_formats::angles::joint_angles;
use motion_formats::conditions::Conditions;
use motion_formats::results::Measure;
use motion_formats::scene::{Scene, SceneClip};
use motion_metrics::{Input, StrikeMode, Totals};
use motion_sim::settings::standard;

use crate::sweeps::{Files, of_scene, plan, value};
use crate::synthetic::root;

const STEP: f64 = 1.0 / 60.0;
/// The commit of a run that is not from a checkout.
const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn data() -> PathBuf {
    std::env::var_os("MOTION_DATA").map_or_else(|| root().join("data"), PathBuf::from)
}

fn stage(name: &str) -> Stage {
    let file = root().join(format!("scenes/{name}.scene.ron"));
    Stage::load(&file, &root(), &data()).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn named(measures: &[Measure], name: &str) -> f64 {
    let found = measures.iter().find(|m| m.name == name);
    found.unwrap_or_else(|| panic!("no value {name}")).value
}

// AC: MP-08.1
#[test]
#[ignore = "needs data"]
fn the_flat_walk_stays_up_for_30_s_with_the_help_of_its_own_helper() {
    let stage = stage("walk-flat");
    let setup = Setup {
        settings: &standard(),
        commit: COMMIT,
        conditions: None,
    };
    let played = episode::run(&stage, &setup, None).expect("an episode");
    let totals = Totals::of(&Input {
        episode: &played.episode,
        strikes: StrikeMode::Skip,
        reference: played.reference.as_ref(),
    })
    .expect("totals");
    let measures = totals
        .measures(&Conditions::new(BTreeMap::new()))
        .expect("values");
    let share = named(&measures, "helper_share");
    eprintln!(
        "walk-flat: falls {}, measured {} s, helper_share {share:.1} %",
        named(&measures, "falls"),
        named(&measures, "measured_time"),
    );
    assert!(named(&measures, "falls") < 0.5, "it fell");
    assert!((named(&measures, "measured_time") - 30.0).abs() < 1e-6);
    assert!((40.0..=100.0).contains(&share), "helper_share {share}");
}

/// The time in the clip alone at which the right hand is fastest, and that speed in m/s.
fn peak_of_the_cross(stage: &Stage) -> (f64, f64) {
    let alone = Stage {
        scene: Scene {
            clips: stage.scene.clips.as_ref().map(|c| {
                vec![SceneClip {
                    start_step: 0,
                    ..c[1].clone()
                }]
            }),
            ..stage.scene.clone()
        },
        body: stage.body.clone(),
        clips: vec![stage.clips[1].clone()],
    };
    let track = Track::new(&alone, STEP).expect("a track");
    let hand = stage.body.part_index("right_hand").expect("a hand");
    let duration = alone.clips[0].sampler.duration();
    let speed = |t: f64| {
        let pose = track.pose_held(t);
        let v = part_states(&stage.body, &pose).expect("states")[hand].velocity;
        f64::from(v.map(|x| x * x).iter().sum::<f32>().sqrt())
    };
    (0..=100_000_u32)
        .map(|k| f64::from(k) * STEP)
        .take_while(|&t| t < duration)
        .map(|t| (t, speed(t)))
        .fold(
            (0.0, 0.0),
            |best, now| if now.1 > best.1 { now } else { best },
        )
}

/// `stage` with the limits of the joint above the chest taken away.
fn without_spine_limits(stage: &Stage) -> Stage {
    let mut wide = stage.clone();
    for axis in wide
        .body
        .joints
        .iter_mut()
        .filter(|j| j.child == "chest")
        .flat_map(|j| &mut j.axes)
    {
        axis.limits.min = -std::f32::consts::PI;
        axis.limits.max = std::f32::consts::PI;
    }
    wide
}

/// The stage of `stage` with the punch starting at `start`.
fn started_at(stage: &Stage, start: u32) -> Stage {
    let mut scene = stage.scene.clone();
    if let Some(clips) = scene.clips.as_mut() {
        clips[1].start_step = start;
    }
    Stage {
        scene,
        ..stage.clone()
    }
}

// AC: MP-08.5
#[test]
#[ignore = "needs data"]
fn at_the_hit_the_spine_needs_no_clamp() {
    // §5.2: at the hit the spine needs -9° to 11° about Y, inside its limits, in every phase of the
    // walk. The angles are those of the track over a body without limits on that joint, that is
    // `inverse(B) · turn(yaw) · P · r` before the clamp.
    let stage = stage("walk-punch");
    let (peak_at, peak) = peak_of_the_cross(&stage);
    eprintln!("cross_right alone: fastest at {peak_at:.3} s, {peak:.2} m/s");
    let wide = without_spine_limits(&stage);
    let joint = stage
        .body
        .joints
        .iter()
        .position(|j| j.child == "chest")
        .expect("a spine");
    let chest = stage.body.part_index("chest").expect("a chest");
    // The step whose target time is nearest the peak, counted from the start of the punch.
    let nearest = |k: &i32| (f64::from(*k + 1) * STEP - peak_at).abs();
    let peak_offset = (0..72_i32)
        .min_by(|a, b| nearest(a).total_cmp(&nearest(b)))
        .expect("steps");
    let (lower, upper) = ((-11.0_f32).to_radians(), 13.0_f32.to_radians());
    let (mut seen_y, mut combinations, mut clamped) = ((f32::MAX, f32::MIN), 0_u32, 0_u32);
    // The nearest clamped step before and after the peak, in steps, and the largest clamp there.
    let mut before = (i32::MAX, 0.0_f64);
    let mut after = (i32::MAX, 0.0_f64);
    for start in 60_u32..160 {
        let [kept, free] =
            [&stage, &wide].map(|s| Track::new(&started_at(s, start), STEP).expect("a track"));
        let at_peak = free.pose(f64::from(start) * STEP + f64::from(peak_offset + 1) * STEP);
        let angles = joint_angles(
            at_peak.expect("a pose").joints[joint].rotation,
            &stage.body.joints[joint],
        );
        for (angle, axis) in angles.iter().zip(&stage.body.joints[joint].axes) {
            assert!(
                (axis.limits.min - 1e-4..=axis.limits.max + 1e-4).contains(angle),
                "start {start}: {angle} rad is outside the limits {:?}",
                axis.limits
            );
        }
        seen_y = (seen_y.0.min(angles[1]), seen_y.1.max(angles[1]));
        for k in 0..72_i32 {
            let t = f64::from(start) * STEP + f64::from(k + 1) * STEP;
            let turn = |track: &Track, body| {
                let pose = track.pose(t).expect("a pose");
                quat(part_states(body, &pose).expect("states")[chest].rotation)
            };
            let off = angle(turn(&kept, &stage.body).inverse() * turn(&free, &wide.body));
            combinations += 1;
            if off > 1e-3 {
                clamped += 1;
                let d = k - peak_offset;
                let slot = if d < 0 { &mut before } else { &mut after };
                if d.abs() < slot.0 {
                    *slot = (d.abs(), off);
                } else if d.abs() == slot.0 {
                    slot.1 = slot.1.max(off);
                }
            }
        }
    }
    eprintln!(
        "spine Y at the hit: {:.1}° to {:.1}°",
        seen_y.0.to_degrees(),
        seen_y.1.to_degrees()
    );
    eprintln!(
        "clamped: {clamped} of {combinations} combinations ({:.1} %)",
        100.0 * f64::from(clamped) / f64::from(combinations)
    );
    eprintln!(
        "nearest clamped step: {} steps before the peak (clamp moves the chest by {:.3} rad), {} steps after (by {:.3} rad)",
        before.0, before.1, after.0, after.1
    );
    assert!(
        seen_y.0 >= lower && seen_y.1 <= upper,
        "the spine needs {:.1}° to {:.1}° about Y at the hit, not -11° to 13°",
        seen_y.0.to_degrees(),
        seen_y.1.to_degrees()
    );
}

// AC: MP-08.5
#[test]
#[ignore = "needs data"]
fn the_cross_alone_peaks_at_6_9_m_per_s() {
    // A sweep of one setting, one grid scene of 1 s and one punch: only the clip's peak is wanted.
    let walk = stage("walk-flat").scene;
    let short = Scene {
        name: "short".to_owned(),
        steps: 60,
        ..walk
    };
    let files = Files::holding(&[short]);
    files.write_scene("punch", &stage("walk-punch").scene);
    let sweep = plan(&["short"], &[], 60, 1, &[500.0]);
    let sweep = motion_drive::sweep::Sweep::prepare(
        sweep,
        files.root(),
        &data(),
        standard(),
        COMMIT.to_owned(),
    )
    .expect("a sweep");
    let outcome = sweep.run(None).expect("an outcome");
    let values = of_scene(&outcome, "walk-punch-starts");
    let peak = value(&values, "clip_peak_limb_speed").expect("the peak of the clip");
    eprintln!("clip_peak_limb_speed {peak:.3} m/s");
    assert!((peak - 6.9).abs() <= 0.3, "{peak} m/s");
}
