//! Extension framework: the custom-editor API (traits), registries, the JSON model and the
//! data-driven extension that turns manifests into contributions.

pub mod api;
pub mod data_driven;
pub mod model;
pub mod registry;
pub mod widgets;

pub mod sdk;
pub(crate) mod sdk_activation;
