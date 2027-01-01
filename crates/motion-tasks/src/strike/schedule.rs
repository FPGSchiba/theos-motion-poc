//! The strikes of an episode (P12 spec, §5.2 and §5.4): when each is told and due, how the punch is laid
//! over the walk for them, and where their targets are.
//!
//! Nothing gives a strike away before its notice. The punch stands still in its guard until a few steps
//! before the due step, fewer than the shortest notice, and the start of a layer depends only on strikes
//! that are over.

use std::iter::once;

use glam::DVec3;
use motion_clips::rotation::{array3, vec3};
use motion_drive::Driver;
use motion_formats::body::{Body, Role};
use motion_formats::episode::PartState;
use motion_formats::scene::{Hold, Scene, SceneClip};
use rand_chacha::ChaCha8Rng;

use super::files::FRAMES_PER_SECOND;
use crate::numbers::narrow;
use crate::parts::first_with_role;
use crate::tracking::reference::moment;
use crate::{Range, StepRange, TaskError};

/// How many steps after a due step the next punch, in its guard, is laid over the last one.
pub const RECOVERY_STEPS: u32 = 48;

/// How many whole steps of an episode follow a due step at least.
pub const AFTER_STEPS: u32 = 30;

/// A strike as it is drawn. It is due at the end of step `due` and told `notice` steps before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planned {
    /// The step at whose end the strike is due.
    pub due: u32,
    /// How many steps before that it is told, from 1 to `due + 1`.
    pub notice: u32,
    /// The target minus the place of the clip's fist at the due time, in world axes, in m.
    pub offset: [f64; 3],
}

impl Planned {
    /// The step before which the strike is told first.
    #[must_use]
    pub fn told_from(&self) -> u32 {
        (self.due + 1).saturating_sub(self.notice)
    }
}

/// A strike with its target in the world and the fist speed the clip has at its peak.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// The strike as it was drawn.
    pub planned: Planned,
    /// The place in the world the fist should be at, in m.
    pub target: [f32; 3],
    /// The speed of the clip's fist relative to its pelvis at the due time, in m/s.
    pub speed: f64,
}

/// What the strikes of an episode are drawn from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draws {
    /// The steps from the start, or from the due step of the last strike, to the next notice.
    pub pause: StepRange,
    /// How many steps before it is due a strike is told.
    pub notice: StepRange,
    /// How far a target may be from the place of the clip's fist, to each side, in m.
    pub r#box: [f64; 3],
}

/// The clip of a punch and its two frames, in 1/60 s of the clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Punch<'a> {
    /// The file, relative to the data folder.
    pub file: &'a str,
    /// The end of the guard, where the clip is held until the punch.
    pub hold_frame: u32,
    /// Where the fist is fastest; after `hold_frame`.
    pub peak_frame: u32,
}

impl Draws {
    /// The strike after the one due in step `last`, or the first one for 0. Draws the pause, the notice and
    /// the three numbers of the offset. Expects checked ranges.
    pub(super) fn strike(&self, last: u32, rng: &mut ChaCha8Rng) -> Planned {
        let told_from = last + self.pause.draw(rng);
        let notice = self.notice.draw(rng);
        let offset = self.r#box.map(|side| Range::new(-side, side).draw(rng));
        Planned {
            due: told_from + notice - 1,
            notice,
            offset,
        }
    }
}

/// The strikes of an episode of `steps`, drawn one after the other until one has fewer than
/// [`AFTER_STEPS`] steps after its due step. Expects checked ranges.
pub fn draw(draws: &Draws, steps: u32, rng: &mut ChaCha8Rng) -> Vec<Planned> {
    let mut strikes = Vec::new();
    let mut last = 0;
    loop {
        let strike = draws.strike(last, rng);
        if strike.due + AFTER_STEPS >= steps {
            return strikes;
        }
        strikes.push(strike);
        last = strike.due;
    }
}

/// The punch for every strike, to be laid over the walk: each is held at the end of its guard until its
/// peak falls on the end of the due step. The guard after the last strike is held past the end of the
/// episode, and is left out when it would begin only then.
#[must_use]
pub fn layers(strikes: &[Planned], punch: &Punch<'_>, steps: u32) -> Vec<SceneClip> {
    let at = narrow(f64::from(punch.hold_frame) / f64::from(FRAMES_PER_SECOND));
    // How long the clip plays from the hold to the peak; a step is as long as a frame.
    let lead = punch.peak_frame.saturating_sub(punch.hold_frame);
    let starts = once(0).chain(strikes.iter().map(|strike| strike.due + RECOVERY_STEPS));
    // The last observation shows the clip one step after the end, and its velocity there looks a little
    // further ahead.
    let ends = strikes
        .iter()
        .map(|strike| (strike.due + 1).saturating_sub(lead))
        .chain(once(steps + 2));
    starts
        .zip(ends)
        .filter(|&(start_step, _)| start_step < steps)
        .map(|(start_step, until_step)| SceneClip {
            file: punch.file.to_owned(),
            start_step,
            from: Some(at),
            hold: Some(Hold { at, until_step }),
        })
        .collect()
}

/// `planned` with the targets and speeds that the track of `driver` gives; `part` is the place of the
/// fist in `body`. The doll has no say in them.
///
/// # Errors
/// [`TaskError::Stage`] for a strike that is due after the end of the scene, or told before its start or
/// before the last one is over, and those of [`moment`]; [`TaskError::Observe`] for a body without a
/// pelvis.
pub fn placed(
    planned: &[Planned],
    driver: &Driver,
    body: &Body,
    part: usize,
) -> Result<Vec<Strike>, TaskError> {
    check(planned, driver.scene())?;
    let pelvis = first_with_role(body, Role::Pelvis, "Pelvis")?;
    planned
        .iter()
        .map(|&planned| {
            let parts = moment(driver, body, driver.end_of(planned.due))?.parts;
            let fist = &parts[part];
            Ok(Strike {
                planned,
                target: array3(vec3(fist.position) + DVec3::from(planned.offset)),
                speed: relative_speed(fist, &parts[pelvis]),
            })
        })
        .collect()
}

/// Every strike lies within `scene`, and at most one is told at a time.
fn check(planned: &[Planned], scene: &Scene) -> Result<(), TaskError> {
    // The first step before which nothing of an earlier strike is told.
    let mut free = 0;
    for strike in planned {
        let problem = if strike.due >= scene.steps {
            "ends before a strike is due"
        } else if strike.notice > strike.due + 1 {
            "begins after a strike is told"
        } else if strike.told_from() < free {
            "tells of two strikes at a time"
        } else {
            free = strike.due + 2;
            continue;
        };
        return Err(TaskError::Stage {
            scene: scene.name.clone(),
            problem: problem.to_owned(),
        });
    }
    Ok(())
}

/// The speed of `fist` relative to `pelvis`, in m/s, as a strike report has it.
pub(super) fn relative_speed(fist: &PartState, pelvis: &PartState) -> f64 {
    (vec3(fist.velocity) - vec3(pelvis.velocity)).length()
}
