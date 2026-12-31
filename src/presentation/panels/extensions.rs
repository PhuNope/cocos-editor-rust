//! Extension Manager: every loaded extension with what it contributed, the message map,
//! and the undo history. Useful when writing custom editors.

use egui::{RichText, Ui};

use crate::extension::api::{Panel, PanelEnv};

#[derive(Default)]
pub struct ExtensionsPanel {
    tab: usize,
    sdk:SdkPanel,
}

impl Panel for ExtensionsPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.horizontal(|ui| {
            for (i, t) in ["Extensions", "Plugin SDK", "Components", "Messages"].iter().enumerate() {
                if ui.selectable_label(self.tab == i, *t).clicked() {
                    self.tab = i;
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.tab {
            0 => {
                for e in &env.reg.extensions {
                    let title = format!("{}  {}", e.title, if e.builtin { "(built-in)" } else { "" });
                    egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(&e.name).show(ui, |ui| {
                        if !e.description.is_empty() {
                            ui.label(&e.description);
                        }
                        ui.label(RichText::new(format!("name: {}   version: {}   author: {}", e.name, e.version, e.author)).weak());
                        ui.label(RichText::new(format!("from: {}", e.origin)).weak().small());
                        ui.label(e.summary.join(", "));
                        egui::CollapsingHeader::new("Contributions").id_salt((&e.name, "c")).show(ui, |ui| {
                            for (k, d) in &e.items {
                                ui.label(format!("{k}: {d}"));
                            }
                        });
                    });
                }
                ui.add_space(6.0);
                ui.label(RichText::new("Use Plugin SDK to review and install data-only packages. Loose project plugins are not auto-loaded.").weak().small());
            }
            1=>self.sdk.show(ui,env.ctx),
            2 => {
                egui::Grid::new("schemas").striped(true).num_columns(4).show(ui, |ui| {
                    for h in ["Id", "Category", "Properties", "From"] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for s in env.ctx.schemas.iter() {
                        ui.label(&s.id);
                        ui.label(&s.category);
                        ui.label(s.properties.len().to_string());
                        ui.label(&s.source);
                        ui.end_row();
                    }
                });
            }
            _ => {
                egui::Grid::new("msgs").striped(true).num_columns(2).show(ui, |ui| {
                    for (m, owners) in env.ctx_router_listing() {
                        ui.label(RichText::new(m).monospace());
                        ui.label(owners.join(", "));
                        ui.end_row();
                    }
                });
            }
        });
    }
}

/// The router lives outside the context; the shell copies its listing into the store.
trait RouterListing {
    fn ctx_router_listing(&self) -> Vec<(String, Vec<String>)>;
}

impl RouterListing for PanelEnv<'_> {
    fn ctx_router_listing(&self) -> Vec<(String, Vec<String>)> {
        self.ctx
            .store
            .get("__messages")
            .and_then(|j| serde_json::from_value::<Vec<(String, Vec<String>)>>(j.clone()).ok())
            .unwrap_or_default()
    }
}

#[derive(Default)]
pub struct HistoryPanel;

impl Panel for HistoryPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.horizontal(|ui| {
            if ui.add_enabled(env.ctx.history.can_undo(), egui::Button::new("⟲ Undo")).clicked() {
                env.ctx.undo();
            }
            if ui.add_enabled(env.ctx.history.can_redo(), egui::Button::new("⟳ Redo")).clicked() {
                env.ctx.redo();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if let Some(r) = env.ctx.history.redo_label() {
                ui.label(RichText::new(format!("next redo: {r}")).weak().italics());
            }
            for (v, l) in env.ctx.history.labels() {
                ui.label(format!("#{v}  {l}"));
            }
            if env.ctx.history.is_empty() {
                ui.label(RichText::new("No changes yet").weak());
            }
        });
    }
}

#[derive(Default)]
struct SdkPanel{
    path:String,raw:String,review:Option<crate::extension::sdk::Package>,remove:Option<(String,String)>,message:String,
}
impl SdkPanel{
    fn show(&mut self,ui:&mut Ui,ctx:&mut crate::application::EditorContext){
        use crate::extension::sdk::{Change,Package};
        ui.heading("Plugin SDK v1 · Reviewed local packages");
        ui.label("JSON only. No DLL, WASM, npm hooks, shell or downloaded project code. Install disabled; Enable explicitly.");
        let blocked=ctx.asset_identity_busy()||ctx.prefab_edit_url().is_some()||!ctx.plugin_ui.ready||ctx.plugin_ui.pending.is_some();
        if !ctx.plugin_ui.status.is_empty(){ui.label(&ctx.plugin_ui.status);}
        if blocked{ui.weak("Plugin changes blocked while runtime/build/prefab work is active or catalog is unavailable.");}
        ui.add_enabled_ui(!blocked,|ui|{
            ui.horizontal_wrapped(|ui|{
                #[cfg(windows)] if ui.button("Choose Manifest (.json)").clicked(){
                    match crate::infrastructure::layout_file::choose_plugin_manifest(){Ok(Some(path))=>self.path=path.display().to_string(),Ok(None)=>{},Err(e)=>self.message=e}
                }
                ui.add(egui::TextEdit::singleline(&mut self.path).hint_text("Absolute manifest path").desired_width(250.));
                let review_button=ui.button("Review File");
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("sdk-review-file"),review_button.rect));
                if review_button.clicked(){
                    self.review=None;
                    match crate::infrastructure::plugin_catalog::review_file(std::path::Path::new(&self.path)){Ok(p)=>{self.review=Some(p);self.message.clear();},Err(e)=>self.message=e}
                }
            });
            ui.collapsing("Paste manifest JSON",|ui|{
                ui.add(egui::TextEdit::multiline(&mut self.raw).desired_rows(5).desired_width(f32::INFINITY));
                if ui.button("Review Pasted JSON").clicked(){
                    self.review=None;
                    match Package::review(self.raw.clone()){Ok(p)=>{self.review=Some(p);self.message.clear();},Err(e)=>self.message=e}
                }
            });
            if let Some(p)=&self.review{
                if let Ok(m)=p.manifest(){
                    ui.group(|ui|{
                        ui.strong(format!("Review {} v{}",m.name,m.version));
                        ui.label(&m.description);ui.monospace(&p.sha256);
                        ui.label(format!("SDK {} · Permissions: {:?}",m.sdk_version,m.permissions));
                        ui.label(format!("{} docks · {} components · {} commands · {} drawers · {} gizmos · {} import / {} build rules",m.panels.len(),m.contributions.components.len(),m.contributions.messages.len(),m.contributions.drawers.len(),m.contributions.gizmos.len(),m.contributions.import_rules.len(),m.contributions.build_rules.len()));
                        let old=ctx.plugin_ui.catalog.packages.get(&m.name);
                        if let Some(old)=old{if let Ok(previous)=old.manifest(){ui.label(format!("Update: {} → {}. Previous permissions: {:?}. Will disable existing package until re-enabled.",previous.version,m.version,previous.permissions));ui.weak(&old.sha256);}}
                        ui.collapsing("Exact reviewed manifest",|ui|{egui::ScrollArea::vertical().max_height(170.).show(ui,|ui|{ui.monospace(&p.raw);});});
                        let install_button=ui.button(if old.is_some(){"Install Reviewed Update (Disabled)"}else{"Install Reviewed Package (Disabled)"});
                        #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("sdk-install"),install_button.rect));
                        if install_button.clicked(){
                            ctx.plugin_ui.pending=Some(Change::Install{package:p.clone(),expected:old.map(|p|p.sha256.clone())});
                        }
                    });
                    if ui.button("Clear review").clicked(){self.review=None;}
                }
            }
            if !self.message.is_empty(){ui.colored_label(egui::Color32::YELLOW,&self.message);}
            ui.separator();ui.strong("Installed packages");
            let mut request=None;
            for (name,p) in &ctx.plugin_ui.catalog.packages{
                let active=ctx.plugin_ui.active.contains(name);
                ui.group(|ui|{
                    ui.horizontal_wrapped(|ui|{
                        ui.strong(name);
                        ui.label(if active{"Enabled"}else if p.enabled{"Blocked"}else{"Disabled"});
                        if active||p.enabled{if ui.button("Disable").clicked(){request=Some(Change::Disable{name:name.clone(),sha:p.sha256.clone()});}}
                        if !active{let enable=ui.button("Enable reviewed digest");
                            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("sdk-enable"),enable.rect));
                            if enable.clicked(){request=Some(Change::Enable{name:name.clone(),sha:p.sha256.clone()});}}
                        if ui.button("Review Remove…").clicked(){self.remove=Some((name.clone(),p.sha256.clone()));}
                    });
                    if let Ok(m)=p.manifest(){ui.label(format!("v{} · {:?}",m.version,m.permissions));}
                    if let Some(e)=ctx.plugin_ui.errors.get(name){ui.colored_label(egui::Color32::YELLOW,e);}
                });
            }
            if let Some((name,sha))=self.remove.clone(){
                ui.group(|ui|{
                    ui.label(format!("Remove {name}? Owned UI and commands disappear. Authored scene data and files remain."));
                    ui.monospace(&sha);
                    if ui.button("Confirm Remove").clicked(){request=Some(Change::Remove{name,sha});self.remove=None;}
                    if ui.button("Cancel Remove").clicked(){self.remove=None;}
                });
            }
            if request.is_some()&&ctx.plugin_ui.pending.is_none(){ctx.plugin_ui.pending=request;}
        });
    }
}

#[cfg(test)]
#[test]
fn gd16_review_install_enable_via_native_panel(){
    use crate::{application::{EditorContext,profile::EditorProfile,messages::MessageRouter},domain::asset::{AssetTypeDecl,AssetTypeTable},extension::{registry::Registries,sdk_activation::Manager},infrastructure::{plugin_catalog::Store,fs_repos::{ProjectPaths,FsSceneRepository,FsAssetRepository}},presentation::workbench::Workbench};
    use egui::{Event,Modifiers,PointerButton,Pos2,RawInput,Rect,Id};
    let root=crate::extension::sdk::TestRoot::create().unwrap();let project=root.0.join("project");
    std::fs::create_dir_all(project.join("assets")).unwrap();let paths=ProjectPaths{root:project.clone()};
    let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"texture".into(),label:"Texture".into(),extensions:vec!["png".into()],icon:String::new(),color:None}]};
    let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:types.clone(),max_entries:100}));ctx.asset_types=types;
    let mut reg=Registries::default();let mut router=MessageRouter::default();let mut wb=Workbench::new(crate::infrastructure::loader::load_layout());
    let mut manager=Manager::new(Store::for_project(&root.0.join("user"),&project),&mut reg,&mut router,&mut ctx);
    let path=root.0.join("plugin.json");std::fs::write(&path,include_str!("../../../extensions/sdk-example/package.json")).unwrap();
    let gui=egui::Context::default();let mut panel=SdkPanel{path:path.display().to_string(),..Default::default()};
    let frame=|ctx:&mut EditorContext,panel:&mut SdkPanel,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1200.,1000.))),focused:true,events,..Default::default()},|ui|panel.show(ui,ctx));out.textures_delta.clear();
    };
    let click=|ctx:&mut EditorContext,panel:&mut SdkPanel,id:&str|{
        frame(ctx,panel,vec![]);frame(ctx,panel,vec![]);
        let pos=gui.data(|d|d.get_temp::<Rect>(Id::new(id))).expect("SDK control visible").center();
        frame(ctx,panel,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
    };
    click(&mut ctx,&mut panel,"sdk-review-file");assert!(panel.review.is_some());assert!(ctx.plugin_ui.pending.is_none());
    click(&mut ctx,&mut panel,"sdk-install");assert!(ctx.plugin_ui.pending.is_some());manager.pump(&mut reg,&mut router,&mut ctx,&mut wb);
    assert_eq!(ctx.plugin_ui.catalog.packages.len(),1);assert!(!router.has("sdk.level-tools.spawn"));
    click(&mut ctx,&mut panel,"sdk-enable");assert!(ctx.plugin_ui.pending.is_some());manager.pump(&mut reg,&mut router,&mut ctx,&mut wb);
    assert!(router.has("sdk.level-tools.spawn"));assert!(reg.panel("sdk.level-tools").is_some());
}
