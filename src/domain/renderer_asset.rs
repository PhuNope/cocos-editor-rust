//! Authored, versioned renderer features shared by Camera V2 scenes.
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};
use super::{Component, ComponentId, Node, Value, render_objects};

pub(crate) const PROPERTY: &str = "rendererAsset";
pub(crate) const KIND: &str = "renderer";
pub(crate) const MAX_BYTES: u64 = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Feature {
    pub enabled: bool,
    pub props: BTreeMap<String, Value>,
}

impl Feature {
    pub fn into_component(self, id: ComponentId) -> Component {
        Component { id, type_id: render_objects::TYPE.into(), enabled: self.enabled, props: self.props }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RendererAsset {
    version: u32,
    pub features: Vec<Feature>,
}

impl RendererAsset {
    pub fn from_camera(camera: &Node) -> Self {
        Self { version: 1, features: render_objects::features(camera).map(|f| Feature {
            enabled: f.enabled, props: f.props.clone(),
        }).collect() }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_BYTES { return Err("Renderer Asset exceeds 64 KiB".into()); }
        let asset: Self = serde_json::from_slice(bytes).map_err(|e| format!("Invalid Renderer Asset JSON: {e}"))?;
        asset.validate()?;
        Ok(asset)
    }

    pub fn encode(&self) -> Result<String, String> {
        self.validate()?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())? + "\n";
        if text.len() as u64 > MAX_BYTES { return Err("Renderer Asset exceeds 64 KiB".into()); }
        Ok(text)
    }

    fn validate(&self) -> Result<(), String> {
        if self.version != 1 { return Err("Unsupported Renderer Asset version".into()); }
        if self.features.is_empty() || self.features.len() > render_objects::LIMIT {
            return Err(format!("Renderer Asset requires 1..={} features", render_objects::LIMIT));
        }
        Ok(())
    }
}
