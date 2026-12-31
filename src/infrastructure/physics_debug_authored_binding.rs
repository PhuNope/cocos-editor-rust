//! Bind a trusted native physics preview to the exact local authored graph.
//! No external dependencies, script resolver, or prefab flattening. This is
//! a deterministic export comparison, not runtime attestation.
use crate::application::{build::BuildSnapshot, runtime_scene_identity::AuthoredSceneIdentity};
use super::scene_export::{export_scene, registry::ProjectRegistry};

const MAX_SCENE_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthoredBindingError {
    UnsupportedComponent(String),
    Export(String),
    ExportWarnings,
    Serialization,
    Budget,
}

pub struct AuthoredPreviewBinding {
    identity: AuthoredSceneIdentity,
    native_scene: Vec<u8>,
}

impl AuthoredPreviewBinding {
    /// Run on the build/worker thread. Same namespace, exporter and JSON
    /// serialization as the native Web export; no registry or link guessing.
    pub fn from_snapshot(snapshot: &BuildSnapshot) -> Result<Self, AuthoredBindingError> {
        for node in snapshot.scene.nodes() {
            for component in &node.components {
                if !matches!(component.type_id.as_str(),
                    "cc.RigidBody2D" | "cc.BoxCollider2D" | "cc.CircleCollider2D" |
                    "cc.SpringJoint2D" | "cc.DistanceJoint2D" | "cc.FixedJoint2D" |
                    "cc.HingeJoint2D" | "cc.SliderJoint2D" | "cc.WheelJoint2D" |
                    "cc.RelativeJoint2D" | "cc.MouseJoint2D") {
                    return Err(AuthoredBindingError::UnsupportedComponent(component.type_id.clone()));
                }
            }
        }
        let namespace = snapshot.scene_url.clone()
            .unwrap_or_else(|| format!("unsaved:{}", snapshot.scene.name));
        let exported = export_scene(&snapshot.scene, &namespace, &ProjectRegistry::default())
            .map_err(|e| AuthoredBindingError::Export(e.to_string()))?;
        if !exported.warnings.is_empty() { return Err(AuthoredBindingError::ExportWarnings); }
        let native_scene = serde_json::to_vec_pretty(&exported.table)
            .map_err(|_| AuthoredBindingError::Serialization)?;
        if native_scene.is_empty() || native_scene.len() > MAX_SCENE_BYTES {
            return Err(AuthoredBindingError::Budget);
        }
        Ok(Self { identity: AuthoredSceneIdentity::from_build(snapshot), native_scene })
    }

    pub fn identity(&self) -> &AuthoredSceneIdentity { &self.identity }
    pub fn native_scene(&self) -> &[u8] { &self.native_scene }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Scene, Component, ComponentId, Value, Vec3};

    pub(super) fn snapshot() -> BuildSnapshot {
        let mut scene = Scene::new("Physics");
        let node = scene.create_node(scene.root, "Body", None).unwrap();
        let id = ComponentId(scene.alloc_id());
        scene.node_mut(node).unwrap().components.push(Component {
            id, type_id: "cc.RigidBody2D".into(), enabled: true,
            props: [("type".into(), Value::Enum(2))].into_iter().collect(),
        });
        BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(), project_name: "game".into(), scene,
            scene_url: Some("db://assets/physics.scene".into()), design: (640., 480.),
            interfaces: Default::default(), implementations: Default::default() }
    }

    #[test]
    fn binding_is_deterministic_and_changes_with_scene_content() {
        let mut snapshot = snapshot();
        let a = AuthoredPreviewBinding::from_snapshot(&snapshot).unwrap();
        let b = AuthoredPreviewBinding::from_snapshot(&snapshot).unwrap();
        assert_eq!(a.native_scene(), b.native_scene());
        let node = snapshot.scene.nodes().find(|n| n.id != snapshot.scene.root).unwrap().id;
        snapshot.scene.node_mut(node).unwrap().position = Vec3::new(42., 0., 0.);
        let changed = AuthoredPreviewBinding::from_snapshot(&snapshot).unwrap();
        assert_ne!(a.native_scene(), changed.native_scene());
        assert!(!a.identity().matches(&snapshot.project_name, snapshot.scene_url.as_deref(),
            snapshot.design, &snapshot.scene));
    }

    #[test]
    fn binding_rejects_gameplay_components_and_lossy_export() {
        let mut snapshot = snapshot();
        let node = snapshot.scene.nodes().find(|n| n.id != snapshot.scene.root).unwrap().id;
        snapshot.scene.node_mut(node).unwrap().components[0].type_id = "game.Player".into();
        assert!(matches!(AuthoredPreviewBinding::from_snapshot(&snapshot),
            Err(AuthoredBindingError::UnsupportedComponent(_))));
        snapshot.scene.node_mut(node).unwrap().components[0].type_id = "cc.RigidBody2D".into();
        snapshot.scene.node_mut(node).unwrap().tag = "Player".into();
        assert!(matches!(AuthoredPreviewBinding::from_snapshot(&snapshot), Err(AuthoredBindingError::ExportWarnings)));
    }
}

#[cfg(test)]
pub(crate) fn test_snapshot() -> BuildSnapshot { tests::snapshot() }
