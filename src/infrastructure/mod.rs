//! Infrastructure layer: files, manifests, embedded data. Implements application ports.

pub mod build;
pub mod engine;
pub mod fs_repos;
pub mod ide;
pub mod loader;
pub mod layout_file;
pub mod manifest;
pub mod programs;
pub mod packages;
pub mod scene_export;
pub mod ts_scripts;

pub mod semantic_metadata;
pub mod callable_metadata;

pub mod semantic_generator;

pub mod web_compilation;
pub mod native_event_package;
pub mod native_event_content;

mod host_process;
pub mod web_compiler;

mod shader_artifacts;
pub mod shader_compiler;

mod shader_discovery;

mod prepared_shader_bundle;

pub mod shader_catalog;

mod shader_receipt_store;

pub mod physics_debug_transport;
pub mod physics_debug_launcher;
pub mod physics_debug_worker;
pub mod physics_debug_http;
pub mod physics_debug_http_server;
pub mod physics_debug_preview_assets;
pub mod physics_debug_browser_launcher;

pub mod physics_debug_preview_launch;

pub mod physics_debug_authored_binding;

pub mod physics_debug_preview_build;

mod physics_debug_playback_mailbox;

pub mod game_runtime_artifacts;

pub mod game_runtime_stage;
pub(crate) mod game_sprite;
mod game_audio;
pub(crate) mod game_render_objects;
pub(crate) mod game_renderer_asset;
mod game_material;
mod game_mesh;
mod game_chunks;

pub mod managed_game_readiness;

#[cfg(any(test, windows, target_os = "linux"))]
mod game_live_qualification;
#[cfg(any(test, windows, target_os = "linux"))]
mod game_camera_frame;
#[cfg(any(test, windows, target_os = "linux"))]
mod game_camera_input;
#[cfg(any(target_os="linux",windows))]
mod game_debug_io;

pub(crate) mod managed_game_worker;

#[cfg(any(test, windows, target_os = "linux"))]
mod game_persistent_qualification;

#[cfg(target_os = "linux")]
mod game_linux_scope;

#[cfg(windows)]
mod game_windows_job;

#[cfg(windows)]
mod game_windows_readiness_pipe;

#[cfg(test)]
pub(crate) mod layout_save_fixture;

pub(crate) mod atomic_scene_file;
pub mod scene_recovery;

pub(crate) mod asset_identity;

pub mod asset_import;

pub mod asset_bundles;
pub(crate) mod audio_preview;
pub(crate) mod plugin_catalog;
pub mod project_git;

mod source_map;

pub mod event_migration;
pub mod feature_discovery;
pub mod feature_profiles;

pub(crate) mod feature_physical;

pub mod addressables;
pub mod bundle_feature_discovery;
