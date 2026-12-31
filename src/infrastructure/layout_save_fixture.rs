//! Disk-backed acceptance fixture shared by detached staging and EditorApp tests.
use crate::{
    application::{EditorContext, layout_import::{export_layout, LayoutImportPlan}, profile::EditorProfile},
    domain::{NodeId, Scene, Vec3},
    domain::asset::{AssetTypeTable, AssetTypeDecl},
    infrastructure::{fs_repos::{FsSceneRepository, FsAssetRepository, ProjectPaths}, host_process::RunDirectory},
};
use std::{fs, path::{Path, PathBuf}};

pub(crate) const SCENE_URL: &str = "db://assets/scenes/runtime-shared-mesh.scene";
pub(crate) const SCENE_REL: &str = "assets/scenes/runtime-shared-mesh.scene";
pub(crate) const JSON: &str = include_str!("../../tests/fixtures/viewer-layout-v1.json");
pub(crate) const OWNERS: [(NodeId, &str, &str, Vec3); 3] = [
    (NodeId(4), "Left", "5e747022-2bfb-aa20-817b-70bf816f56f7", Vec3::new(-9.25, 2., 0.)),
    (NodeId(6), "Center", "5e747222-2bfb-ad86-837b-73e5816f5a5d", Vec3::new(1.5, -2., 0.)),
    (NodeId(8), "Right", "5e747c22-2bfb-be84-757b-5ddb816f4293", Vec3::new(90., 0., 0.)),
];
const ASSETS: [&str; 3] = ["assets/crystal.mesh", "assets/crystal.mtl", "assets/jade.mtl"];

pub(crate) struct LayoutSaveFixture {
    root: RunDirectory,
    source: Vec<(PathBuf, Vec<u8>)>,
    original_bytes: Vec<u8>,
}
impl LayoutSaveFixture {
    pub(crate) fn new() -> Self {
        let root = RunDirectory::create().unwrap();
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
        let mut source = Vec::new();
        for rel in ASSETS.into_iter().chain([SCENE_REL]) {
            let bytes = fs::read(sample.join(rel)).unwrap();
            let path = root.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, &bytes).unwrap();
            if rel != SCENE_REL { source.push((path, bytes)); }
        }
        let original_bytes = fs::read(root.0.join(SCENE_REL)).unwrap();
        Self { root, source, original_bytes }
    }

    pub(crate) fn root(&self) -> &Path { &self.root.0 }

    pub(crate) fn open(&self) -> EditorContext {
        let paths = ProjectPaths { root: self.root().to_owned() };
        let types = AssetTypeTable { types: [("scene", "scene"), ("model", "mesh"), ("material", "mtl"), ("advancedmesh","advancedmesh"),("scriptable","asset"),("prefab","prefab")]
            .into_iter().map(|(id, ext)| AssetTypeDecl {
                id: id.into(), label: id.into(), extensions: vec![ext.into()], icon: String::new(), color: None,
            }).collect() };
        let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(FsSceneRepository { paths: paths.clone() }),
            Box::new(FsAssetRepository { paths, types, max_entries: 100 }));
        ctx.refresh_assets();
        ctx.open_scene(SCENE_URL);
        Self::viewport(&mut ctx);
        ctx
    }

    pub(crate) fn viewport(ctx: &mut EditorContext) {
        ctx.profile.project.design_width = 640.;
        ctx.profile.project.design_height = 480.;
    }

    pub(crate) fn bytes(&self) -> Vec<u8> { fs::read(self.root().join(SCENE_REL)).unwrap() }

    /// Exercise the native application commands. Only Save Scene may modify the file.
    pub(crate) fn apply_and_save(&self, ctx: &mut EditorContext) -> (Scene, Vec<u8>) {
        assert_eq!(ctx.scene_url.as_deref(), Some(SCENE_URL));
        let original = ctx.scene.clone();
        assert_eq!(self.bytes(), self.original_bytes);
        ctx.selection.select_node(NodeId(4));
        let selection = ctx.selection.nodes().to_vec();
        assert_eq!(ctx.prepare_layout_import_preview(JSON).unwrap(), (3, 3));
        assert_eq!(ctx.scene, original);
        assert_eq!(self.bytes(), self.original_bytes);
        assert!(ctx.discard_layout_import_preview());
        assert!(ctx.history.is_empty());
        assert_eq!(self.bytes(), self.original_bytes);
        ctx.prepare_layout_import_preview(JSON).unwrap();
        assert_eq!(ctx.apply_layout_import_preview().unwrap(), 3);
        let mut expected = original.clone();
        for (id, _, _, pos) in OWNERS { expected.node_mut(id).unwrap().position = pos; }
        assert_eq!(ctx.scene, expected);
        assert_eq!(ctx.selection.nodes(), selection.as_slice());
        assert_eq!(ctx.history.len(), 1);
        assert!(ctx.history.is_dirty());
        assert_eq!(self.bytes(), self.original_bytes, "Apply is not a scene save");
        // Negative control: a fresh read before Save must still see the original.
        assert_eq!(self.open().scene, original, "unsaved Apply leaked to disk");
        ctx.undo();
        assert_eq!(ctx.scene, original);
        ctx.redo();
        assert_eq!(ctx.scene, expected);
        assert_eq!(self.bytes(), self.original_bytes);
        ctx.save_scene();
        assert!(!ctx.history.is_dirty(), "explicit Save Scene failed");
        let saved = self.bytes();
        assert_ne!(saved, self.original_bytes);
        assert_eq!(serde_json::from_slice::<Scene>(&saved).unwrap(), expected);
        self.assert_unchanged(&saved);
        (expected, saved)
    }

    pub(crate) fn assert_reopened(&self, ctx: &EditorContext, expected: &Scene) {
        assert_eq!(ctx.scene_url.as_deref(), Some(SCENE_URL));
        assert_eq!(&ctx.scene, expected);
        assert!(ctx.history.is_empty() && !ctx.history.is_dirty());
        assert!(ctx.selection.nodes().is_empty());
        assert_eq!(crate::domain::asset::runtime_scene_node_uuid(SCENE_URL, ctx.scene.root),
            "5e747522-2bfb-b29f-7c7b-68e0816f4e78");
        for (id, name, uuid, pos) in OWNERS {
            let node = ctx.scene.node(id).unwrap();
            assert_eq!(node.name, name);
            assert_eq!(node.position, pos);
            assert_eq!(crate::domain::asset::runtime_scene_node_uuid(SCENE_URL, id), uuid);
        }
        let export = export_layout(ctx).unwrap();
        assert!(LayoutImportPlan::prepare(ctx, &export).unwrap().changes().is_empty());
        assert!(LayoutImportPlan::prepare(ctx, JSON).unwrap().changes().is_empty());
    }

    pub(crate) fn assert_unchanged(&self, saved: &[u8]) {
        assert_eq!(self.bytes(), saved, "runtime altered authored scene file");
        for (path, before) in &self.source { assert_eq!(&fs::read(path).unwrap(), before); }
    }
}
