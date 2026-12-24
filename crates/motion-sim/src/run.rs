//! The loop for callers without needs of their own (§6.6).

use std::ops::ControlFlow;

use motion_formats::episode::{EndReason, Step};

use crate::world::empty_step;
use crate::{Controls, SimError, World};

/// Steps the world `steps` times, going on from where it is.
///
/// `controller` is called before each step and sets what drives the body in it. It always finds
/// [`Controls::rest`], so a push or a helper lasts for one step unless it is set again. `on_step`
/// gets each step once it is done, and ends the run with [`ControlFlow::Break`].
///
/// Returns [`EndReason::Finished`] after all steps and [`EndReason::Stopped`] after a break, also
/// one on the last step.
///
/// # Errors
/// Those of [`World::step`], for controls that do not fit the body. The steps before it are done.
pub fn run_scene<C, F>(
    world: &mut World,
    steps: u32,
    mut controller: C,
    mut on_step: F,
) -> Result<EndReason, SimError>
where
    C: FnMut(&World, &mut Controls),
    F: FnMut(&Step) -> ControlFlow<()>,
{
    let mut step = empty_step();
    let mut controls = Controls::rest(world.body());
    let axes = world.body().axis_count();
    for _ in 0..steps {
        controls.reset_to_rest(axes);
        controller(world, &mut controls);
        world.step(&controls, &mut step)?;
        if on_step(&step).is_break() {
            return Ok(EndReason::Stopped);
        }
    }
    Ok(EndReason::Finished)
}
