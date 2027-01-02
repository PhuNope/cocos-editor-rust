//! Domain layer: the editor's data model. Depends on nothing but serde.

pub mod asset;
pub mod math;
pub mod material;
pub mod prefab;
pub(crate) mod render_objects;
pub(crate) mod renderer_asset;
pub mod physics;
pub mod scene;
pub mod static_mesh;
pub mod scriptable;
pub mod schema;
pub mod value;

pub use math::{Affine2, Color, Vec2, Vec3};
pub use scene::{Component, ComponentId, Node, NodeId, Scene, Subtree};
pub use schema::{ComponentSchema, PropertySchema, SchemaRegistry};
pub use value::{Value, ValueKind};

pub mod semantic;

pub mod signals;

pub mod asset_identity;

pub mod shape_edit;

pub mod tile_authoring;

pub mod scene_helpers2d;

pub mod animation;
pub mod animation_asset;
pub mod ui_authoring;
pub mod runtime_ui;
pub mod shader_graph;
pub mod particles;
pub mod runtime_systems;
pub mod audio_mixer;

pub mod advanced_tools;
pub mod feature_discovery;
pub mod feature_profiles;

pub mod content_addressables;

pub mod bundle_feature_stripping;
