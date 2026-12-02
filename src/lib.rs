//! A scene editor in the spirit of Cocos Creator, written in Rust.
//!
//! Layers (dependencies point inwards):
//! - `domain`         — scene graph, values, component schemas (pure data)
//! - `application`    — commands/undo, selection, messages, use cases; ports for IO
//! - `infrastructure` — files, manifests, embedded data (implements the ports)
//! - `extension`      — the custom-editor API: traits, registries, JSON-driven extensions
//! - `presentation`   — egui panels and the app shell

pub mod application;
pub mod domain;
pub mod extension;
pub mod infrastructure;
pub mod presentation;
