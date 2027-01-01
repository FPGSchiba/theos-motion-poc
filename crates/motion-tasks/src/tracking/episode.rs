//! What a task adds to following clips ([`Rules`]), and one episode (P10 spec, §5.2): built from a seed
//! or from a given stage, with the rules that end it.

use motion_drive::episode::set_up;
use motion_drive::{Driver, Stage};
use motion_formats::body::{Body, Role};
use motion_formats::episode::{PartState, Step};
use motion_formats::layout::Layout;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::HelperSettings;
use motion_metrics::{FallRule, is_broken};
use motion_sim::World;

use super::layout::{corrections, observations};
use super::lost::is_lost;
use super::observe::Observer;
use super::reference::{Moment, moment, targets};
use super::reward::{Fixed, TERMS, Weighted};
use super::settings::LostLimits;
use crate::TaskError;
use crate::broken::is_out_of_bounds;
use crate::delay::Delay;
use crate::parts::first_with_role;

/// How an episode ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// It reached its length without a fall.
    Survived,
    /// The fall rule said the body fell.
    Fell,
    /// A state was no simulation to go on with.
    Broken,
    /// The doll was too far from the clip; only in training.
    Lost,
}

/// What every environment of a task shares.
pub struct Shared {
    /// The task's name, for its errors.
    pub name: &'static str,
    /// The plain body, before an episode randomises it.
    pub body: Body,
    /// What the policy reads and writes: [`observations`] and then the task's own terms, and
    /// [`corrections`] as the only action.
    pub layout: Layout,
    /// The names of the reward terms: those of [`TERMS`](super::reward::TERMS) and then the task's own.
    pub terms: Vec<String>,
    /// The weights and widths of the shared reward terms.
    pub weights: Weighted,
    /// The physics of every world.
    pub physics: PhysicsSettings,
    /// The helper at full strength, which the reward measures the torque against.
    pub helper: HelperSettings,
    /// When an episode in training is lost.
    pub lost: LostLimits,
}

impl Shared {
    /// The layout and the reward terms begin with the shared ones, which [`Tracker`](super::Tracker)
    /// writes, and the action is the shared one.
    ///
    /// # Errors
    /// [`TaskError::Rules`] naming the task.
    pub(super) fn check(&self) -> Result<(), TaskError> {
        let refuse = |problem| {
            Err(TaskError::Rules {
                task: self.name,
                problem,
            })
        };
        if !fits(&self.layout, &self.body) {
            return refuse(
                "has a layout that does not begin with the shared observations and end in the shared \
                 action",
            );
        }
        let names = self.terms.iter().take(TERMS.len());
        if !names.eq(TERMS.iter().map(|term| term.name)) {
            return refuse("has reward terms that do not begin with the shared ones");
        }
        Ok(())
    }
}

/// One episode as a seed gives it.
#[derive(Clone, Debug)]
pub struct Drawn<P> {
    /// The scene, body and clips.
    pub stage: Stage,
    /// The control delay, in steps.
    pub delay_steps: u32,
    /// What the episode asks besides its stage.
    pub plan: P,
}

/// What a task adds to following clips.
pub trait Rules: Send + Sync + 'static {
    /// What an episode asks besides its stage, as it is drawn.
    type Plan: Send;
    /// The same once the track of the clips is known.
    type Goal: Send;

    /// What every environment of the task shares.
    fn shared(&self) -> &Shared;

    /// The training episode of `seed`.
    ///
    /// # Errors
    /// [`TaskError`] when the drawn body or scene is not valid.
    fn draw(&self, seed: u64) -> Result<Drawn<Self::Plan>, TaskError>;

    /// What `plan` asks of an episode with this `driver` and `body`; called once per episode, before
    /// its first observation.
    ///
    /// # Errors
    /// [`TaskError`] for a plan that does not fit the episode.
    fn goal(&self, plan: Self::Plan, driver: &Driver, body: &Body)
    -> Result<Self::Goal, TaskError>;

    /// Writes every number of the observation after the shared ones, all of `out`. `parts` is the doll
    /// now, `next` the step to come.
    fn observe(&self, goal: &Self::Goal, parts: &[PartState], next: u32, out: &mut [f32]);

    /// Writes every weighted reward term after the shared ones, all of `out`, for the step `now` that
    /// just ended. It is called again for the same step when that turns out to be broken.
    fn reward(&self, goal: &Self::Goal, now: &Step, out: &mut [f32]);
}

/// What ends an episode before its length.
pub(crate) struct EndRules {
    pub(crate) fall: FallRule,
    /// The place of the pelvis, in body order.
    pub(crate) pelvis: usize,
    /// When the doll is lost; none in an evaluation, which ends as `motion_drive::episode::run`
    /// does: it knows neither this rule nor the 100 m of training.
    pub(crate) lost: Option<LostLimits>,
}

impl EndRules {
    /// How `step` ends the episode, if it does: broken before fallen before lost. `clip` has the
    /// parts of the clip at the end of the step.
    pub(crate) fn judge(&self, step: &Step, clip: &[PartState]) -> Option<Ending> {
        let broken = if self.lost.is_some() {
            is_out_of_bounds(step)
        } else {
            is_broken(step)
        };
        let lost =
            |limits: &LostLimits| is_lost(limits, &step.parts[self.pelvis], &clip[self.pelvis]);
        if broken {
            Some(Ending::Broken)
        } else if self.fall.is_fallen(step) {
            Some(Ending::Fell)
        } else if self.lost.as_ref().is_some_and(lost) {
            Some(Ending::Lost)
        } else {
            None
        }
    }
}

/// An episode being played: its stage and the parts that play and judge it.
pub(super) struct Episode<G> {
    pub(super) stage: Stage,
    pub(super) delay_steps: u32,
    pub(super) driver: Driver,
    pub(super) world: World,
    pub(super) delay: Delay,
    pub(super) rules: EndRules,
    pub(super) observer: Observer,
    pub(super) fixed: Fixed,
    /// The clip at the end of the last step; after a reset, at the start.
    pub(super) clip: Moment,
    /// What the episode asks besides following the clip.
    pub(super) goal: G,
}

impl<G> Episode<G> {
    /// The training episode of `seed`.
    ///
    /// # Errors
    /// [`TaskError`] when the drawn body or scene is not valid, or the world refuses them.
    pub(super) fn of_seed<R: Rules<Goal = G>>(task: &R, seed: u64) -> Result<Self, TaskError> {
        Self::new(task, task.draw(seed)?, Some(task.shared().lost))
    }

    /// An evaluation of `stage` with `plan` as it is: no delay, and never lost.
    ///
    /// # Errors
    /// [`TaskError::Stage`] for a stage without a clip or a body the layout is not for, and
    /// those of [`Episode::of_seed`].
    pub(super) fn of_stage<R: Rules<Goal = G>>(
        task: &R,
        stage: Stage,
        plan: R::Plan,
    ) -> Result<Self, TaskError> {
        if stage.clips.is_empty() {
            return Err(unfit(&stage, "has no clip to follow"));
        }
        // The names of the axes are in the layout, so an equal count is not enough.
        if !fits(&task.shared().layout, &stage.body) {
            return Err(unfit(&stage, "has a body with other axes than the layout"));
        }
        let drawn = Drawn {
            stage,
            delay_steps: 0,
            plan,
        };
        Self::new(task, drawn, None)
    }

    fn new<R: Rules<Goal = G>>(
        task: &R,
        drawn: Drawn<R::Plan>,
        lost: Option<LostLimits>,
    ) -> Result<Self, TaskError> {
        let shared = task.shared();
        let Drawn {
            stage,
            delay_steps,
            plan,
        } = drawn;
        let body = &stage.body;
        let (driver, world) = set_up(&stage, &shared.physics).map_err(TaskError::Drive)?;
        let clip = moment(&driver, body, 0.0)?;
        // The reward and the observer do not say so when these differ.
        if clip.parts.len() != body.parts.len()
            || targets(&driver, body, 0).len() != body.axis_count()
        {
            return Err(unfit(&stage, "has a clip with other parts than its body"));
        }
        let observer = Observer::new(body)?;
        Ok(Self {
            delay: Delay::new(delay_steps, body.axis_count()),
            rules: EndRules {
                fall: FallRule::new(body, &stage.scene.ground)?,
                pelvis: first_with_role(body, Role::Pelvis, "Pelvis")?,
                lost,
            },
            // The torque is measured against the full helper, whatever helper the stage has.
            fixed: Fixed::new(body, &shared.helper, &shared.physics)?,
            goal: task.goal(plan, &driver, body)?,
            observer,
            stage,
            delay_steps,
            driver,
            world,
            clip,
        })
    }
}

/// Whether `layout` is for `body`: its shared terms and its action are those of the body.
fn fits(layout: &Layout, body: &Body) -> bool {
    layout.observations.starts_with(&observations(body)) && layout.actions == [corrections(body)]
}

fn unfit(stage: &Stage, problem: &str) -> TaskError {
    TaskError::Stage {
        scene: stage.scene.name.clone(),
        problem: problem.to_owned(),
    }
}
