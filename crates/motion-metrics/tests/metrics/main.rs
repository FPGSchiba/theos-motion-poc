//! Behaviour tests of the metrics. One module per task, and `support` for the synthetic walker
//! and the episodes they all build.

#![cfg(test)]

mod aim;
mod episode;
mod fall;
mod helper;
mod joint_error;
mod limb_speed;
mod measure;
mod measure_errors;
mod measure_reference;
mod sliding;
mod strike_oracle;
mod strikes;
mod support;
mod totals;
