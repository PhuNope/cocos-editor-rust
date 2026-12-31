//! Code shared by the editor (`cocos_editor_rs`) and the Dashboard (`dashboard`), so both read
//! engines, the launch arguments and the look the same way. Nothing here knows about scenes or
//! panels: it is the small common ground between two separate programs.
//!
//! - [`engines`]: find installed Cocos Creator engines, create a custom engine folder.
//! - [`engine_features`]: the TypeScript engine features (ScriptableObject, editor API...) and
//!   keeping a custom engine's copy of them current.
//! - [`contract`]: how the Dashboard starts the editor (arguments, program names, settings folder).
//! - [`os`]: open a folder in the system file manager.
//! - [`style`]: theme colours as data; [`theme`] (feature `ui`): the egui palette and drawn icons.

pub mod contract;
pub mod engine_features;
pub mod engines;
pub mod os;
pub mod style;
#[cfg(feature = "ui")]
pub mod theme;
pub mod project_health;
