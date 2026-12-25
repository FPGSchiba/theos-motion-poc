//! When a later clip plays, and which later clips are refused. Every clip is synthetic.

use motion_drive::Track;
use motion_formats::clip::Clip;

use crate::stages::{PUNCH_AT, STEP, cut, played, punch_over_walk, stage_of, track_of};
use crate::synthetic::{human, punch, walk};

#[test]
fn the_times_of_a_layer_are_in_episode_time() {
    let body = human();
    let alone = track_of(&stage_of(&body, 0.0, &[played(&walk(&body), 0)]));
    assert_eq!(alone.layer_times(), Vec::new());
    let times = punch_over_walk(&body, 0.0).layer_times();
    assert_eq!(times.len(), 1);
    let got = [
        times[0].start,
        times[0].full_from,
        times[0].full_to,
        times[0].end,
    ];
    for (got, want) in got.iter().zip([2.0, 2.25, 2.95, 3.2]) {
        assert!((got - want).abs() < 1e-9, "{times:?}");
    }
}

#[test]
fn a_later_clip_that_is_cyclic_or_plays_for_less_than_half_a_second_is_refused() {
    let body = human();
    let base = walk(&body);
    let clip = punch(&body);
    // The message of the refusal, or `None` for a clip that is accepted.
    let refusal = |later: &Clip, from: Option<f32>| {
        let mut later = played(later, PUNCH_AT);
        later.file = "clips/later.clip.json".to_owned();
        later.from = from;
        let stage = stage_of(&body, 0.0, &[played(&base, 0), later]);
        Track::new(&stage, STEP).err().map(|e| e.to_string())
    };
    let cyclic = refusal(&base, None).expect("a cyclic clip is refused");
    assert!(cyclic.contains("clips/later.clip.json"), "{cyclic}");
    assert!(cyclic.contains("cyclic"), "{cyclic}");
    for (later, from) in [(cut(&clip, 30), None), (clip.clone(), Some(0.71))] {
        let short = refusal(&later, from).expect("a short clip is refused");
        assert!(short.contains("clips/later.clip.json"), "{short}");
        assert!(short.contains("0.5 s"), "{short}");
    }
    assert!(
        refusal(&clip, Some(5.0)).is_some(),
        "it starts past its end"
    );
    // Exactly 0.5 s, also where the `f32` of `from` is a little more than the number written.
    assert_eq!(refusal(&cut(&clip, 31), None), None);
    assert_eq!(refusal(&clip, Some(0.7)), None);
    assert_eq!(refusal(&cut(&clip, 67), Some(0.6)), None);
}
