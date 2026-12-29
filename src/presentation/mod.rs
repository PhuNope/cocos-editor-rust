//! Presentation layer: egui panels, drawers, menus, the dock workbench and the app shell.

pub mod app;
pub mod core_extension;
pub mod dnd;
pub mod drawers;
pub mod menus;
pub mod object_field;
mod palette;
mod scene_tabs;
pub mod panels;
pub mod ping;
pub mod shortcuts;
pub mod theme;
pub mod workbench;

pub mod physics_debugger;

pub mod physics_debug_viewport;

pub mod physics_debug_session_owner;

mod physics_playback_controls;
