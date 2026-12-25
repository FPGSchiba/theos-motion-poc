//! The sweep (§5.6): the plan file, the grid of settings, the best setting of a grid, and the run
//! that gives the values of R1.

mod best;
mod check;
mod names;
mod plan;
mod punches;
mod read;
mod run;
mod setting;
mod values;

pub use plan::{Grid, Plan, PunchPlan};
pub use run::{Outcome, Sweep};
pub use setting::Setting;
