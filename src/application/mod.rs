//! Application layer: use cases over the domain (commands, history, selection, messages).
//! Depends on the domain only; outside services come in through `ports`.

pub mod actions;
pub mod build;
pub mod export_presets;
pub mod camera_bookmarks;
pub mod commands;
pub mod console;
pub mod context;
pub mod engine;
pub mod history;
pub mod hierarchy_edit;
pub mod layout_import;
mod layout_mesh;
pub mod keymap;
pub mod messages;
pub mod packages;
pub mod palette;
pub mod recent_assets;
pub mod filesystem;
pub mod ports;
pub mod profile;
pub(crate) mod render_features;
pub mod material_preview;
pub mod search;
pub mod selection;
pub mod settings;
pub mod templates;

pub use context::{EditorContext, Message, UiRequest};
pub use selection::Selection;

pub mod semantic_generation;

pub mod shader_compilation;

pub mod shader_discovery;

pub mod shader_catalog;

pub mod shader_batch;

pub mod shader_recipe_edit;

pub mod shader_renderer_context;

pub mod shader_delivery;

pub mod shader_transfer;

pub mod physics_inspection;

pub mod physics_debug_session;

pub mod runtime_scene_identity;

pub mod physics_debug_playback;

pub mod managed_game_lifecycle;
pub(crate) mod camera_input;

pub mod scene_recovery;


pub mod asset_import;

pub mod asset_bundles;

pub mod inspector_properties;

pub mod resource_picker;

pub mod complex_properties;

pub mod schema_migration;

pub mod scene_guides;

pub mod tile_authoring;

pub mod scene_helpers2d;

pub mod scene3d;
pub(crate) mod game_debug;
pub(crate) mod scene3d_edit;

pub mod scene_navigation;

pub mod animation;
pub mod ui_authoring;
pub mod rendering_authoring;
pub mod project_health;

pub mod advanced_tools;

pub(crate) mod production_readiness;

pub mod managed_inspector;
pub mod feature_discovery;
pub mod feature_profiles;

pub mod addressables;

pub mod addressable_build;
