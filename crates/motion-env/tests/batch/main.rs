//! Behaviour of the batch: reset, step, restarts, seeds, failures and threads (MP-05.2 to
//! MP-05.4). One test binary, so that the synthetic environment of `support` is used by all.

mod basics;
mod conformance;
mod failures;
mod parallel;
mod support;
