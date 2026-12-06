//! Detached renderer context authoring for Engine's material preparation modes.
//! The Engine remains authoritative for reflection, pass state and GPU support.
use std::collections::BTreeSet;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use super::shader_discovery::ShaderPreparationMode;

pub const COLOR_FORMATS: [&str; 5] = ["rgba8unorm", "rgba8unorm-srgb", "bgra8unorm", "bgra8unorm-srgb", "rgba16float"];
pub const DEPTH_FORMATS: [&str; 4] = ["depth16unorm", "depth24plus", "depth24plus-stencil8", "depth32float"];
pub const VERTEX_FORMATS: [(&str, u32); 8] = [
    ("float32", 4), ("float32x2", 8), ("float32x3", 12), ("float32x4", 16),
    ("uint32", 4), ("uint32x2", 8), ("uint32x4", 16), ("unorm8x4", 4),
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RendererContext {
    pub vertex_buffers: Vec<VertexBuffer>,
    pub color_formats: Vec<String>,
    pub depth_format: Option<String>,
    pub sample_count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VertexBuffer {
    pub slot: u32,
    pub stride: u32,
    pub step_mode: String,
    pub attributes: Vec<VertexAttribute>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VertexAttribute {
    pub location: u32,
    pub offset: u32,
    pub format: String,
}

impl RendererContext {
    /// Explicit empty starter: no invented shader inputs or attachments.
    pub fn empty() -> Self {
        Self { vertex_buffers: vec![], color_formats: vec![], depth_format: None, sample_count: 1 }
    }

    /// Bound visual authoring even for an invalid raw draft.
    pub fn check_limits(&self) -> Result<(), String> {
        if self.vertex_buffers.len() > 8 || self.color_formats.len() > 4
            || self.vertex_buffers.iter().any(|b| b.attributes.len() > 16) {
            return Err("Renderer context exceeds Engine collection limits".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.check_limits()?;
        if ![1, 4].contains(&self.sample_count)
            || self.color_formats.iter().any(|f| !COLOR_FORMATS.contains(&f.as_str()))
            || self.depth_format.as_ref().is_some_and(|f| !DEPTH_FORMATS.contains(&f.as_str())) {
            return Err("Unsupported attachment format or sample count".into());
        }
        if self.color_formats.is_empty() && self.depth_format.is_none() {
            return Err("Choose at least one color or depth attachment".into());
        }
        let mut slots = BTreeSet::new();
        let mut locations = BTreeSet::new();
        for b in &self.vertex_buffers {
            if b.slot > 7 || !slots.insert(b.slot) || !(4..=2048).contains(&b.stride)
                || b.stride % 4 != 0 || !["vertex", "instance"].contains(&b.step_mode.as_str())
                || b.attributes.is_empty() {
                return Err(format!("Invalid or duplicate vertex buffer slot {}", b.slot));
            }
            let mut ranges = Vec::new();
            for a in &b.attributes {
                let size = VERTEX_FORMATS.iter().find(|(name, _)| *name == a.format.as_str())
                    .map(|(_, size)| *size).ok_or("Unsupported vertex format")?;
                let end = a.offset.checked_add(size).ok_or("Vertex attribute offset overflow")?;
                if a.location > 15 || !locations.insert(a.location) || a.offset % 4 != 0
                    || end > b.stride || ranges.iter().any(|&(lo, hi)| a.offset < hi && end > lo) {
                    return Err(format!("Duplicate location or invalid vertex attribute range at {}", a.location));
                }
                ranges.push((a.offset, end));
            }
        }
        Ok(())
    }

    pub fn add_buffer(&mut self) -> Result<(), String> {
        self.check_limits()?;
        if self.vertex_buffers.len() >= 8 { return Err("Vertex buffer limit reached".into()); }
        let slot = (0..8).find(|slot| !self.vertex_buffers.iter().any(|b| b.slot == *slot))
            .ok_or("No free vertex buffer slot")?;
        // Do not invent an attribute: the author must choose a location/format.
        self.vertex_buffers.push(VertexBuffer { slot, stride: 4, step_mode: "vertex".into(), attributes: vec![] });
        Ok(())
    }

    pub fn add_attribute(&mut self, buffer: usize) -> Result<(), String> {
        self.check_limits()?;
        let location = (0..16).find(|location| !self.vertex_buffers.iter().flat_map(|b| &b.attributes)
            .any(|a| a.location == *location)).ok_or("No free vertex attribute location")?;
        let b = self.vertex_buffers.get_mut(buffer).ok_or("Unknown vertex buffer")?;
        if b.attributes.len() >= 16 { return Err("Vertex attribute limit reached".into()); }
        // Find an unused aligned 4-byte span; do not silently expand stride.
        let offset = (0..b.stride.min(2048)).step_by(4).find(|&offset| {
            offset + 4 <= b.stride && b.attributes.iter().all(|a| {
                let Some((_, size)) = VERTEX_FORMATS.iter().find(|(name, _)| *name == a.format.as_str()) else { return false; };
                a.offset.checked_add(*size).is_some_and(|end| offset + 4 <= a.offset || offset >= end)
            })
        }).ok_or("Increase stride or free an aligned attribute range first")?;
        b.attributes.push(VertexAttribute { location, offset, format: "float32".into() });
        Ok(())
    }
}

pub fn context_value(mode: &ShaderPreparationMode) -> Option<&Value> {
    match mode {
        ShaderPreparationMode::Reflected { .. } => None,
        ShaderPreparationMode::Material { context } | ShaderPreparationMode::UiMask { context, .. }
        | ShaderPreparationMode::DynamicMaterial { context, .. } | ShaderPreparationMode::DynamicUiMask { context, .. } => Some(context),
    }
}

pub fn read_context(mode: &ShaderPreparationMode) -> Result<Option<RendererContext>, String> {
    let Some(value) = context_value(mode) else { return Ok(None); };
    // Missing depthFormat is not the same as an explicit null.
    if value.get("depthFormat").is_none() { return Err("Missing explicit depthFormat".into()); }
    let context: RendererContext = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    context.check_limits()?;
    Ok(Some(context))
}

/// Writes only the context; draft layout may be incomplete until Apply.
pub fn write_context(mode: &mut ShaderPreparationMode, context: &RendererContext) -> Result<(), String> {
    context.check_limits()?;
    let target = match mode {
        ShaderPreparationMode::Reflected { .. } => return Err("Reflected mode uses a different policy schema".into()),
        ShaderPreparationMode::Material { context } | ShaderPreparationMode::UiMask { context, .. }
        | ShaderPreparationMode::DynamicMaterial { context, .. } | ShaderPreparationMode::DynamicUiMask { context, .. } => context,
    };
    *target = serde_json::to_value(context).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn validate_context_for_authoring(mode: &ShaderPreparationMode) -> Result<(), String> {
    if let Some(context) = read_context(mode)? { context.validate()?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid() -> RendererContext {
        let mut c = RendererContext::empty();
        c.color_formats.push("rgba8unorm".into());
        c.add_buffer().unwrap();
        c.vertex_buffers[0].stride = 16;
        c.add_attribute(0).unwrap();
        c.add_attribute(0).unwrap();
        c
    }

    #[test]
    fn layout_checks_global_locations_alignment_ranges_and_attachments() {
        let c = valid();
        assert!(c.validate().is_ok());
        let mut bad = c.clone();
        bad.vertex_buffers[0].attributes[1].location = 0;
        assert!(bad.validate().is_err());
        let mut bad = c.clone();
        bad.vertex_buffers[0].attributes[1].offset = 2;
        assert!(bad.validate().is_err());
        let mut bad = c.clone();
        bad.vertex_buffers[0].attributes[1].offset = 0;
        assert!(bad.validate().is_err());
        let mut bad = c.clone();
        bad.vertex_buffers[0].attributes[1].format = "float32x4".into();
        assert!(bad.validate().is_err());
        let mut bad = c.clone();
        bad.add_buffer().unwrap();
        bad.add_attribute(1).unwrap();
        bad.vertex_buffers[1].attributes[0].location = 0;
        assert!(bad.validate().is_err());
        let mut bad = c.clone();
        bad.sample_count = 2;
        assert!(bad.validate().is_err());
        let mut bad = c;
        bad.color_formats.clear();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn context_edits_preserve_mode_and_attachment_order() {
        let mut c = valid();
        c.color_formats.push("rgba16float".into());
        c.color_formats.swap(0, 1);
        c.depth_format = Some("depth24plus-stencil8".into());
        let mut mode = ShaderPreparationMode::DynamicUiMask {
            context: json!({}), stages: json!([{"stage":"enabled","depth":1}]), flags: 32,
        };
        write_context(&mut mode, &c).unwrap();
        assert_eq!(read_context(&mode).unwrap(), Some(c));
        let encoded = serde_json::to_value(&mode).unwrap();
        assert_eq!(encoded["flags"], 32);
        assert_eq!(encoded["stages"][0]["depth"], 1);
        assert_eq!(encoded["context"]["colorFormats"], json!(["rgba16float","rgba8unorm"]));
        assert!(validate_context_for_authoring(&mode).is_ok());
        let mut malformed = mode;
        if let ShaderPreparationMode::DynamicUiMask { context, .. } = &mut malformed {
            context.as_object_mut().unwrap().remove("depthFormat");
        }
        assert!(read_context(&malformed).is_err());
        let reflected = ShaderPreparationMode::Reflected { policy: json!({"id":"compute"}) };
        assert_eq!(read_context(&reflected).unwrap(), None);
    }

    #[test]
    fn additions_are_bounded_and_do_not_expand_stride() {
        let mut c = RendererContext::empty();
        c.add_buffer().unwrap();
        c.add_attribute(0).unwrap();
        let before = c.clone();
        assert!(c.add_attribute(0).is_err());
        assert_eq!(c, before);
        for _ in 1..8 { c.add_buffer().unwrap(); }
        assert!(c.add_buffer().is_err());
    }
}
