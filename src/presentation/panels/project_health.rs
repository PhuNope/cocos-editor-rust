use crate::{application::{project_health::{audit,Report},Selection,UiRequest},extension::api::{Panel,PanelEnv}};
#[derive(Default)]
pub struct ProjectHealthPanel{report:Option<Report>,message:String,filter:String,feature_discovery:super::feature_discovery_view::FeatureDiscoveryView}
impl Panel for ProjectHealthPanel{
    fn ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        ui.heading("Project Health · GD17");
        self.feature_discovery.ui(ui,env);
        ui.weak("Read-only snapshot. Saved dependency audit and active graph are separate; no auto-fix.");
        ui.collapsing("EV7 · Legacy Event Migration (offline)",|ui|{
            ui.weak("Save all documents and close the Editor before Apply/Undo. Dry run is read-only for assets. Review exact target and argument mapping; no automatic string coercion.");
            if let Some(root)=env.ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())){
                let exe=std::env::current_exe().map(|p|p.display().to_string()).unwrap_or_else(|_|"cocos_editor_rs.exe".into());
                let command=format!("& \"{exe}\" --event-migration plan \"{}\"",root.display());
                ui.monospace(&command);
                if ui.button("Copy PowerShell dry-run command").clicked(){ui.ctx().copy_text(command);}
                ui.weak("Apply: --event-migration apply <project> <reviewFingerprint> [repairs.json]. Undo: --event-migration undo <project> <transaction>. See docs/EV7_EVENT_MIGRATION_PLAN.md.");
            }
        });
        ui.horizontal_wrapped(|ui|{
            let button=ui.button("Run Health Audit");
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("gd17-health-audit"),button.rect));
            if button.clicked(){
                match audit(env.ctx){Ok(r)=>{self.report=Some(r);self.message.clear()},Err(e)=>{self.report=None;self.message=e}}
            }
            if let Some(r)=&self.report{if ui.button("Copy JSON Report").clicked(){if let Ok(s)=serde_json::to_string_pretty(r){ui.ctx().copy_text(s);}}}
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter findings"));
        });
        if !self.message.is_empty(){ui.colored_label(egui::Color32::YELLOW,&self.message);}
        if let Some(r)=&self.report{
            ui.label(format!("{} assets · {} parsed dependency sources · {} errors · {} warnings · {} omitted",
                r.assets,r.dependency_sources,r.items.iter().filter(|i|i.level=="error").count(),r.items.iter().filter(|i|i.level=="warning"||i.level=="warn").count(),r.omitted));
            if r.items.is_empty(){ui.label("No findings within this audit scope.");}
            let q=self.filter.to_lowercase();
            egui::ScrollArea::vertical().show(ui,|ui|{
                for i in r.items.iter().filter(|i|q.is_empty()||format!("{} {} {}",i.level,i.area,i.message).to_lowercase().contains(&q)){
                    ui.group(|ui|{
                        ui.horizontal_wrapped(|ui|{
                            ui.colored_label(if i.level=="error"{egui::Color32::LIGHT_RED}else if i.level=="info"{egui::Color32::LIGHT_BLUE}else{egui::Color32::YELLOW},format!("{} · {}",i.level,i.area));
                            if let Some(panel)=&i.panel{if ui.small_button("Open tools").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel(panel.clone()));}}
                            if let Some(url)=&i.url{if ui.small_button("Locate asset").clicked(){if env.ctx.asset(url).is_some(){env.ctx.selection.set(Selection::Asset(url.clone()));env.ctx.ui_requests.push(UiRequest::OpenPanel("assets".into()));}}}
                        });
                        ui.label(&i.message);if let Some(u)=&i.url{ui.weak(u);}
                    });
                }
            });
        }
    }
}

#[cfg(test)]
#[test]fn gd17_native_health_audit_button_reports_missing_startup_without_writes(){
    use crate::{application::{EditorContext,profile::EditorProfile},infrastructure::fs_repos::{ProjectPaths,FsSceneRepository,FsAssetRepository},domain::asset::AssetTypeTable,extension::registry::Registries};
    let root=crate::extension::sdk::TestRoot::create().unwrap();
    std::fs::create_dir_all(root.0.join("assets")).unwrap();
    let paths=ProjectPaths{root:root.0.clone()};let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:AssetTypeTable::default(),max_entries:100}));
    let reg=Registries::default();ctx.profile.project.game_start_scene=Some(crate::domain::asset::uuid_for_url("db://assets/missing.scene"));
    let initial=ctx.scene.clone();
    let gui=egui::Context::default();let mut panel=ProjectHealthPanel::default();
    let frame=|ctx:&mut EditorContext,panel:&mut ProjectHealthPanel,events:Vec<egui::Event>|{
        let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1000.,800.))),focused:true,events,..Default::default()},|ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
    };
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    let pos=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new("gd17-health-audit"))).unwrap().center();
    frame(&mut ctx,&mut panel,vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true,false]{frame(&mut ctx,&mut panel,vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE}]);}
    let report=panel.report.unwrap();assert!(report.items.iter().any(|i|i.area=="Startup Scene"&&i.level=="error"));assert_eq!(ctx.scene,initial);assert!(ctx.history.is_empty());assert!(!root.0.join("settings").exists());
}
