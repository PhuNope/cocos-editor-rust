//! Local authored-scene association policy, independent of wire transport
//! and rendering. This is not a runtime attestation or portable build hash.
use crate::domain::Scene;
use super::build::BuildSnapshot;

/// Immutable authored snapshot retained once at a trusted build boundary.
/// Equality intentionally includes the entire graph (including IDs and
/// allocator state), URL, project label and design size. Conservative
/// false negatives are preferable to mixing unrelated debug geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct AuthoredSceneIdentity {
    project_name: String,
    scene_url: Option<String>,
    design: (f64, f64),
    scene: Scene,
}

impl AuthoredSceneIdentity {
    pub fn from_build(snapshot: &BuildSnapshot) -> Self {
        Self::capture(&snapshot.project_name, snapshot.scene_url.as_deref(),
            snapshot.design, &snapshot.scene)
    }

    pub fn capture(project_name: &str, scene_url: Option<&str>, design: (f64, f64),
        scene: &Scene) -> Self {
        Self { project_name: project_name.to_owned(), scene_url: scene_url.map(str::to_owned),
            design, scene: scene.clone() }
    }

    pub fn matches(&self, project_name: &str, scene_url: Option<&str>,
        design: (f64, f64), scene: &Scene) -> bool {
        self.project_name == project_name && self.scene_url.as_deref() == scene_url
            && self.design == design && &self.scene == scene
    }
}

/// Association belongs to the current session owner, not the receipt.
/// A pending authored snapshot is not eligible until its dedicated
/// verified worker has delivered an authenticated connected frame.
#[derive(Default)]
pub enum RuntimeSceneAssociation {
    #[default]
    Inactive,
    External,
    CompiledFixture,
    PendingAuthoredSnapshot(Box<AuthoredSceneIdentity>),
    AuthoredSnapshot(Box<AuthoredSceneIdentity>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneOverlayAccess {
    MatchingSnapshot,
    Inactive,
    AwaitingAuthoredFrame,
    ExternalRuntime,
    CompiledFixture,
    SceneChanged,
    PrefabEdit,
}

impl SceneOverlayAccess {
    pub fn permits_geometry(self) -> bool { self == Self::MatchingSnapshot }
    pub fn label(self) -> &'static str {
        match self {
            Self::MatchingSnapshot => "Authored snapshot matches",
            Self::Inactive => "No active authored runtime",
            Self::AwaitingAuthoredFrame => "Waiting for verified authored runtime frame",
            Self::ExternalRuntime => "External runtime: use Physics Debugger",
            Self::CompiledFixture => "Compiled fixture: use Physics Debugger",
            Self::SceneChanged => "Authored snapshot differs: rebuild preview",
            Self::PrefabEdit => "Runtime overlay unavailable in Prefab Edit",
        }
    }
}

impl RuntimeSceneAssociation {
    pub fn access(&self, project_name: &str, scene_url: Option<&str>, design: (f64, f64),
        scene: &Scene, prefab_edit: bool) -> SceneOverlayAccess {
        use SceneOverlayAccess::*;
        if prefab_edit { return PrefabEdit; }
        match self {
            Self::Inactive => Inactive,
            Self::PendingAuthoredSnapshot(_) => AwaitingAuthoredFrame,
            Self::External => ExternalRuntime,
            Self::CompiledFixture => CompiledFixture,
            Self::AuthoredSnapshot(identity) if identity.matches(project_name, scene_url, design, scene) => MatchingSnapshot,
            Self::AuthoredSnapshot(_) => SceneChanged,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Inactive => "No active runtime association",
            Self::PendingAuthoredSnapshot(_) => "Authored preview: awaiting verified runtime frame",
            Self::External => "External runtime (scene unverified)",
            Self::CompiledFixture => "Compiled physics fixture (not authored scene)",
            Self::AuthoredSnapshot(_) => "Authored snapshot association",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Vec3;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn authored_identity_uses_exact_build_snapshot_and_not_name_or_node_count() {
        let mut scene = Scene::new("main");
        let body = scene.create_node(scene.root, "body", None).unwrap();
        let build = BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(),
            project_name: "game".into(), scene: scene.clone(),
            scene_url: Some("db://assets/main.scene".into()), design: (640., 480.),
            interfaces: BTreeSet::new(), implementations: BTreeMap::new(),
        };
        let association = RuntimeSceneAssociation::AuthoredSnapshot(Box::new(AuthoredSceneIdentity::from_build(&build)));
        let access = |scene: &Scene, url: Option<&str>, design, prefab| {
            association.access("game", url, design, scene, prefab)
        };
        let url = build.scene_url.as_deref();
        assert_eq!(access(&scene, url, build.design, false), SceneOverlayAccess::MatchingSnapshot);
        scene.node_mut(body).unwrap().position = Vec3::new(5., 0., 0.);
        assert_eq!(scene.len(), build.scene.len());
        assert_eq!(access(&scene, url, build.design, false), SceneOverlayAccess::SceneChanged);
        assert_eq!(access(&build.scene, Some("db://assets/other.scene"), build.design, false), SceneOverlayAccess::SceneChanged);
        assert_eq!(access(&build.scene, url, (800., 480.), false), SceneOverlayAccess::SceneChanged);
        assert_eq!(association.access("other", url, build.design, &build.scene, false), SceneOverlayAccess::SceneChanged);
        assert_eq!(access(&build.scene, url, build.design, true), SceneOverlayAccess::PrefabEdit);
        assert_eq!(access(&build.scene, url, build.design, false), SceneOverlayAccess::MatchingSnapshot);
    }

    #[test]
    fn inactive_pending_external_and_fixture_never_claim_authored_geometry() {
        let scene = Scene::new("main");
        for (association, expected) in [
            (RuntimeSceneAssociation::Inactive, SceneOverlayAccess::Inactive),
            (RuntimeSceneAssociation::PendingAuthoredSnapshot(Box::new(AuthoredSceneIdentity::capture("game", None, (640., 480.), &scene))), SceneOverlayAccess::AwaitingAuthoredFrame),
            (RuntimeSceneAssociation::External, SceneOverlayAccess::ExternalRuntime),
            (RuntimeSceneAssociation::CompiledFixture, SceneOverlayAccess::CompiledFixture),
        ] {
            let access = association.access("game", None, (640., 480.), &scene, false);
            assert_eq!(access, expected);
            assert!(!access.permits_geometry());
        }
    }
}
