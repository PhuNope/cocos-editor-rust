//! UI tests: drive the whole editor through egui frames, without a window, and check what a
//! mouse interaction did. Here: assets dropped on the Scene view and on the Hierarchy.

use std::path::{Path, PathBuf};

use cocos_editor_rs::presentation::app::{EditorApp, LaunchOptions};
use cocos_editor_rs::presentation::panels::assets::AssetDrag;
use egui::{Event, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let name = e.file_name();
        if name == "build" || name == "temp" || name == "library" || name == "local" {
            continue;
        }
        if p.is_dir() {
            copy_dir(&p, &to.join(&name));
        } else {
            std::fs::copy(&p, to.join(&name)).unwrap();
        }
    }
}

struct Harness {
    ctx: egui::Context,
    app: EditorApp,
    pos: Pos2,
}

impl Harness {
    fn new(tag: &str) -> Harness {
        let root = std::env::temp_dir().join(format!("cocos-editor-rs-ui-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        copy_dir(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/sample-project")), &root);
        let ctx = egui::Context::default();
        let launch = LaunchOptions { project: Some(root.clone()), engine: None, ..Default::default() };
        // A screenshot path keeps the run quiet: no IDE files, no saved layout.
        let shot: PathBuf = root.join("ui-test.png");
        let app = EditorApp::new(&ctx, Some(shot), None, None, launch);
        let mut h = Harness { ctx, app, pos: pos2(5.0, 5.0) };
        for _ in 0..3 {
            h.frame(vec![]);
        }
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))), events, ..Default::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
    }

    fn move_to(&mut self, p: Pos2) {
        self.pos = p;
        self.frame(vec![Event::PointerMoved(p)]);
    }

    /// Discover the actual rendered canvas, not a fixed desktop coordinate:
    /// authoring controls can wrap and move the canvas at different widths.
    fn scene_drop_target(&mut self)->Pos2{
        self.frame(vec![]);
        let rect=self.ctx.data(|d|d.get_temp::<Rect>(egui::Id::new("cocos.scene.canvas.rect"))).expect("active Scene canvas");
        assert!([rect.min.x,rect.min.y,rect.max.x,rect.max.y].iter().all(|p|p.is_finite())&&rect.width()>80.&&rect.height()>80.,"Scene canvas unusable: {rect:?}");
        rect.center()
    }

    /// Drop an asset at `p` as if it had been dragged there from the Assets panel.
    fn drop_asset(&mut self, uuid: &str, p: Pos2) {
        // Pressed somewhere inert (the status bar) so no widget starts its own drag.
        let start = pos2(700.0, 893.0);
        self.move_to(start);
        self.frame(vec![Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
        egui::DragAndDrop::set_payload(&self.ctx, AssetDrag(uuid.to_owned()));
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            self.move_to(start + (p - start) * t);
        }
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
        self.frame(vec![]);
    }
}

#[test]
fn prefab_dropped_on_scene_view_is_instantiated() {
    let mut h = Harness::new("scene");
    let prefab = h.app.context().assets.iter().find(|a| a.asset_type == "prefab").map(|a| a.uuid.clone()).expect("the sample project has a prefab");
    let before = h.app.context().scene.len();
    let target=h.scene_drop_target(); h.drop_asset(&prefab,target);
    let after = h.app.context().scene.len();
    let log: Vec<String> = h.app.context().console.entries().iter().map(|e| e.text.clone()).collect();
    assert!(after > before, "the prefab should be placed in the scene (nodes {before} -> {after}); console: {log:#?}");
}

#[test]
fn prefab_dropped_on_hierarchy_is_instantiated() {
    let mut h = Harness::new("hier");
    let prefab = h.app.context().assets.iter().find(|a| a.asset_type == "prefab").map(|a| a.uuid.clone()).unwrap();
    let before = h.app.context().scene.len();
    // Empty space under the tree.
    h.drop_asset(&prefab, pos2(150.0, 420.0));
    let log: Vec<String> = h.app.context().console.entries().iter().map(|e| e.text.clone()).collect();
    assert!(h.app.context().scene.len() > before, "console: {log:#?}");
}

#[test]
fn prefab_really_dragged_from_assets_onto_scene() {
    let mut h = Harness::new("real");
    let before = h.app.context().scene.len();
    let target=h.scene_drop_target();
    h.search_asset("Coin.prefab");
    let start = h.label_pos("Coin.prefab");
    assert!(!h.ctx.data(|d|d.get_temp::<Rect>(egui::Id::new("cocos.assets.search.rect"))).unwrap().contains(start), "drag must start on asset, not search input");
    h.move_to(start);
    h.frame(vec![Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
    for i in 1..=12 {
        let t = i as f32 / 12.0;
        h.move_to(start + (target - start) * t);
    }
    let dragging = egui::DragAndDrop::has_payload_of_type::<AssetDrag>(&h.ctx);
    h.frame(vec![Event::PointerButton { pos: target, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
    h.frame(vec![]);
    let log: Vec<String> = h.app.context().console.entries().iter().map(|e| e.text.clone()).collect();
    assert!(dragging, "dragging the row should carry the asset; console: {log:#?}");
    assert!(h.app.context().scene.len() > before, "console: {log:#?}");
}


#[test]
fn sample_prefabs_and_variant_drop_into_the_scene() {
    let mut h = Harness::new("samples");
    let c = h.app.context();
    if let Err(e) = c.prefab_file("db://assets/prefabs/Big Slime.prefab") { panic!("variant file: {e}") }
    assert_eq!(c.prefab_base("db://assets/prefabs/Big Slime.prefab").map(|a| a.url), Some("db://assets/prefabs/Slime.prefab".to_owned()));
    let (_, big) = c.load_prefab("db://assets/prefabs/Big Slime.prefab").unwrap();
    assert_eq!(big.nodes[0].scale.x, 2.0, "the variant's own scale");
    assert!(big.nodes[0].component("game.Enemy").is_some(), "inherited from Slime");
    for (name, url) in [
        ("Coin", "db://assets/prefabs/Coin.prefab"),
        ("Big Slime", "db://assets/prefabs/Big Slime.prefab"),
        ("Enemy", "db://assets/editor/Enemy.prefab"),
    ] {
        let uuid = h.app.context().asset(url).unwrap().uuid.clone();
        let before = h.app.context().scene.len();
        let target=h.scene_drop_target(); h.drop_asset(&uuid,target);
        assert!(h.app.context().scene.len() > before, "{name} placed");
    }
}

impl Harness {
    /// Locate the painted label, so the test follows the actual tree layout.
    fn search_asset(&mut self,label:&str){
        self.frame(vec![]);let search=self.ctx.data(|d|d.get_temp::<Rect>(egui::Id::new("cocos.assets.search.rect"))).expect("Assets search field");assert!(search.width()>10.&&search.height()>10.);self.click(search.center());self.frame(vec![Event::Text(format!("t:prefab {label}"))]);self.frame(vec![]);
    }
    fn label_pos(&mut self, label: &str) -> Pos2 {
        fn locate(shape: &egui::epaint::Shape, label: &str,clip:Rect) -> Option<Pos2> {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text == label =>
                    {let visible=Rect::from_min_size(t.pos,t.galley.size()).intersect(clip);(visible.width()>1.&&visible.height()>1.).then(||visible.center())},
                egui::epaint::Shape::Vec(items) => items.iter().find_map(|s| locate(s, label,clip)),
                _ => None,
            }
        }
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input, |ui| self.app.draw(ui));
        out.textures_delta.clear();
        out.shapes.iter().find_map(|s| locate(&s.shape, label,s.clip_rect))
            .unwrap_or_else(|| panic!("Missing painted label {label}"))
    }

    fn click(&mut self, pos: Pos2) {
        self.move_to(pos);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
    }
}

#[test]
fn double_click_prefab_and_variant_edit_without_instantiating() {
    for name in ["Big Slime", "Coin"] {
        let mut h = Harness::new(name);
        let scene = h.app.context().scene.clone();
        let scene_url = h.app.context().scene_url.clone();
        let history = h.app.context().history.labels();
        let url = format!("db://assets/prefabs/{name}.prefab");
        h.search_asset(&format!("{name}.prefab"));
        // egui 0.37 counts a triple when the previous two clicks were close
        // in time even if the first was on the search field. Separate them.
        for _ in 0..24 { h.frame(vec![]); }
        let row = h.label_pos(&format!("{name}.prefab"));
        assert!(!h.ctx.data(|d|d.get_temp::<Rect>(egui::Id::new("cocos.assets.search.rect"))).unwrap().contains(row), "double click must target the asset row, not the search input");
        h.click(row);
        assert!(matches!(h.app.context().selection.current(), cocos_editor_rs::application::Selection::Asset(u) if u == &url));
        assert_eq!(h.app.context().scene, scene);
        assert!(h.app.context().prefab_edit_url().is_none());
        h.click(row);
        assert!(h.ctx.input(|i|i.pointer.button_double_clicked(PointerButton::Primary)), "two real row clicks must be a double, not a triple");
        h.frame(vec![]);
        let ctx = h.app.context();
        assert_eq!(ctx.prefab_edit_url(), Some(url.as_str()));
        assert!(ctx.scene_url.is_none() && ctx.history.is_empty());
        assert!(ctx.selection.is_node_selected(ctx.scene.root));
        if name == "Big Slime" {
            let root = ctx.scene.node(ctx.scene.root).unwrap();
            assert_eq!(root.scale.x, 2.);
            assert!(root.component("game.Enemy").is_some());
        }
        h.frame(vec![]);
        let exit = h.label_pos("Exit");
        h.click(exit);
        let ctx = h.app.context();
        assert!(ctx.prefab_edit_url().is_none());
        assert_eq!(ctx.scene, scene);
        assert_eq!(ctx.scene_url, scene_url);
        assert_eq!(ctx.history.labels(), history);
    }
}

#[test]
fn layout_export_is_reachable_from_file_menu() {
    let mut h = Harness::new("layout-export-menu");
    let before = h.app.context().scene.clone();
    let file = h.label_pos("File");
    h.click(file);
    let export = h.label_pos("Export Viewer Layout...");
    h.click(export);
    h.frame(vec![]);
    h.label_pos("Export current authored layout (JSON v1)");
    h.label_pos("Export JSON");
    assert_eq!(h.app.context().scene, before);
    assert!(h.app.context().history.is_empty());
}
