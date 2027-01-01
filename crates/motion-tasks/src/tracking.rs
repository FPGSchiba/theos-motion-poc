//! Following clips: what the tasks share whose doll tracks a clip.
//!
//! [`mod@reference`] gives the clip at a time, [`observe`] and [`reward`] write the numbers and the
//! terms that every such task begins with, [`corrected`] is what the policy may change, and [`lost`]
//! says when the doll is too far from the clip. [`layout`], [`settings`] and [`files`] have the shared
//! parts of the layouts, the settings and the files of a run. Nothing here knows a task.

pub(crate) mod correction;
pub mod files;
pub mod layout;
pub mod lost;
pub mod observe;
pub mod reference;
pub mod reward;
pub mod settings;

pub use correction::corrected;
