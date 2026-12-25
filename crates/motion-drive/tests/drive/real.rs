//! The fixed scenes with the real clips (`motion fetch-clips`). The data folder is `MOTION_DATA`, or
//! `data` in the repository. Run them with `cargo nextest run --run-ignored only real::`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use motion_clips::part_states;
use motion_clips::rotation::{angle, quat};
use motion_drive::episode::{self, Setup};
use motion_drive::{Stage, Track};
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

// AC: MP-08.5
#[test]
#[ignore = "needs data"]
fn the_chest_of_the_punch_needs_the_clamp_away_from_the_hit_only() {
    let stage = stage("walk-punch");
    let (peak_at, peak) = peak_of_the_cross(&stage);
    eprintln!("cross_right alone: fastest at {peak_at:.3} s, {peak:.2} m/s");
    // The hit is the half second around the fastest moment of the hand.
    let hit = 0.25;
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
    let chest = stage.body.part_index("chest").expect("a chest");
    let (mut combinations, mut clamped, mut at_the_hit) = (0_u32, 0_u32, 0.0_f64);
    let mut nearest = f64::MAX;
    for start in 60_u32..160 {
        let mut scene = stage.scene.clone();
        if let Some(clips) = scene.clips.as_mut() {
            clips[1].start_step = start;
        }
        let [kept, free] = [&stage, &wide].map(|s| {
            let s = Stage {
                scene: scene.clone(),
                ..s.clone()
            };
            Track::new(&s, STEP).expect("a track")
        });
        let begin = f64::from(start) * STEP;
        for step in start..start + 72 {
            let t = f64::from(step + 1) * STEP;
            let turn = |track: &Track, body| {
                let pose = track.pose(t).expect("a pose");
                quat(part_states(body, &pose).expect("states")[chest].rotation)
            };
            let off = angle(turn(&kept, &stage.body).inverse() * turn(&free, &wide.body));
            combinations += 1;
            let is_clamped = off > 1e-3;
            clamped += u32::from(is_clamped);
            if is_clamped {
                nearest = nearest.min((t - begin - peak_at).abs());
            }
            if (t - begin - peak_at).abs() <= hit {
                at_the_hit = at_the_hit.max(off);
            }
        }
    }
    eprintln!("nearest clamp to the peak: {nearest:.3} s");
    eprintln!(
        "clamp acts in {clamped} of {combinations} combinations; at most {at_the_hit:.4} rad within {hit} s of the hit"
    );
    assert!(clamped > 0, "the clamp never acts: the probe is gone");
    assert!(
        at_the_hit < 1e-3,
        "the clamp acts at the hit: {at_the_hit} rad"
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
