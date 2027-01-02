//! Built-in panels. Each implements `extension::api::Panel` and is registered by the core
//! extension, exactly like panels from other extensions.

pub mod assets;
pub mod build;
pub mod console;
pub mod extensions;
pub mod game;
pub(crate) mod game_debug;
pub mod hierarchy;
pub mod hierarchy_batch;
pub mod reusable_content;
pub mod inspector;
pub mod layout_import;
pub mod layout_export;
mod selection_layout;
mod node_authoring;
mod layout_ghost;
pub mod scene;
mod scene_snap;
pub mod scene_documents;
pub mod scene_safety;
pub mod settings;

mod physics_gizmos;

mod physics_edit;
pub mod physics_matrix;
pub mod physics_group_names;

pub mod physics_debugger;


pub mod asset_identity;

pub mod asset_import;

pub mod asset_bundles;

mod shape_edit;

pub mod tile_authoring;

mod scene_helpers2d;

pub mod scene3d;
pub(crate) mod scene3d_gizmos;
pub(crate) mod scene3d_placement;

pub(crate) mod animation;

pub(crate) mod ui_authoring;
pub mod rendering_authoring;
pub mod runtime_systems;
pub mod audio_mixer;
pub mod project_git;
pub mod project_health;

pub mod advanced_tools;

pub mod production_readiness;

mod feature_discovery_view;
pub mod feature_build_profiles;

pub mod addressables;

pub(crate) mod bundle_feature_capabilities;
