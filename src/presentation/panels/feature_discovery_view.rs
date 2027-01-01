//! FC1b read-only Project Health section. Tool execution is explicit, async and host-configured.
use crate::{domain::feature_discovery::{Snapshot,TARGETS},extension::api::PanelEnv};
use std::{path::PathBuf,sync::mpsc::{self,Receiver},time::Duration};
#[derive(Default)]
pub(super) struct FeatureDiscoveryView{
    result:Option<Snapshot>,message:Option<String>,query:String,target:usize,
    root:Option<PathBuf>,pending:Option<Receiver<Result<Snapshot,String>>>,
}
impl FeatureDiscoveryView{
    pub(super) fn ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        let collapse=ui.collapsing("FC1 · Project Feature Discovery",|ui|{
            ui.weak("Saved-project union, including unused and disabled authored assets. Advisory only; does not strip or authorize build. Save All before scanning.");
            let root=env.ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned()));
            if self.root!=root{self.result=None;self.pending=None;self.message=None;self.root=root.clone();}
            if let Some(rx)=&self.pending{
                match rx.try_recv(){
                    Ok(Ok(snapshot))=>{self.result=Some(snapshot);self.pending=None;self.message=None;}
                    Ok(Err(e))=>{self.result=None;self.pending=None;self.message=Some(e);}
                    Err(mpsc::TryRecvError::Disconnected)=>{self.pending=None;self.message=Some("Feature discovery host stopped".into());}
                    Err(mpsc::TryRecvError::Empty)=>{ui.spinner();ui.ctx().request_repaint_after(Duration::from_millis(100));}
                }
            }
            ui.horizontal_wrapped(|ui|{
                let before=self.target;
                ui.add_enabled_ui(self.pending.is_none(),|ui|{
                    egui::ComboBox::from_id_salt("fc1b-target").selected_text(TARGETS[self.target]).show_ui(ui,|ui|for (i,t) in TARGETS.iter().enumerate(){ui.selectable_value(&mut self.target,i,*t);});
                });
                if before!=self.target{self.result=None;self.message=None;}
                let button=ui.add_enabled(self.pending.is_none()&&root.is_some()&&env.ctx.feature_discovery_host.is_some(),egui::Button::new("Scan saved project"));
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("fc1b-scan"),button.rect));
                if button.clicked(){if let (Some(root),Some(host))=(root.clone(),env.ctx.feature_discovery_host.clone()){
                    let (tx,rx)=mpsc::channel();let target=TARGETS[self.target];self.pending=Some(rx);self.result=None;self.message=None;
                    std::thread::spawn(move||{let _=tx.send(host.scan(&root,target));});
                }}
                if let Some(s)=&self.result{if ui.button("Copy feature report JSON").clicked(){ui.ctx().copy_text(s.raw.clone());}}
            });
            if env.ctx.feature_discovery_host.is_none(){ui.weak("Trusted host adapter unavailable.");}
            if let Some(root)=root.as_ref(){
                let quote=|s:&str|format!("'{}'",s.replace('\'',"''"));
                let exe=std::env::current_exe().map(|p|p.display().to_string()).unwrap_or_else(|_|"cocos_editor_rs.exe".into());
                if ui.small_button("Copy CLI command").clicked(){ui.ctx().copy_text(format!("& {} --feature-discovery {} {}",quote(&exe),quote(&root.display().to_string()),TARGETS[self.target]));}
                ui.weak("Host requires COCOS_FEATURE_PLAN_TOOL (trusted Engine scripts/feature-clipping/plan-project-cli.mjs), COCOS_SEMANTIC_NODE and COCOS_SEMANTIC_TYPESCRIPT. No project-supplied executable.");
            }
            if let Some(e)=&self.message{ui.colored_label(egui::Color32::YELLOW,e);}
            if let Some(snapshot)=&self.result{
                let r=&snapshot.report;
                let open=r.issues.iter().filter(|i|!i.reviewed&&!i.resolved).count();
                ui.label(format!("{} files · {} exclusions · {} evidence rows · {} unreviewed findings",r.files.len(),r.excluded.len(),r.witnesses.len(),open));
                ui.monospace(&r.fingerprint);
                if let Some(c)=&r.conflict{ui.colored_label(egui::Color32::LIGHT_RED,format!("Feature plan conflict: {c}"));}
                ui.label(format!("Required: {}",r.required.join(", ")));
                ui.label(format!("Preserved: {}",r.preserve.join(", ")));
                if let (Some(s),Some(c))=(&r.semantic,&r.closure){
                    ui.separator();ui.strong("FC1 semantic graph / candidate closure (advisory only)");
                    ui.label(format!("{} checked symbol witnesses · {} registered classes · {} semantic module edges · {} packages",s.symbols.len(),s.classes.len(),s.edges.len(),s.packages.len()));
                    ui.label(format!("{} explicit converters · {} persisted interface IDs",s.converters.len(),s.interface_ids.len()));
                    ui.label(format!("{} reachable / {} not reached in candidate · {}",c.reachable.len(),c.not_reached.len(),c.status));
                    ui.weak("Not reached does not mean removable. Missing project declarations and dynamic or external package findings are visible.");
                    ui.label(format!("Candidate roots: {}",c.candidate_required.join(", ")));
                    if let Some(e)=&c.candidate_conflict{ui.colored_label(egui::Color32::YELLOW,format!("Candidate conflict: {e}"));}
                    ui.collapsing("Semantic classes and selected reachability",|ui|{
                        for cls in s.classes.iter().take(100){ui.monospace(format!("{} · {}",cls.id,cls.source));}
                        for root in c.roots.iter().take(100){ui.label(format!("{} · {}",root.kind,root.file));}
                    });
                }
                if let Some(plan)=&r.plan {
                    let included=plan["included"].as_array().map(|a|a.iter().filter_map(|x|x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                    ui.label(format!("Advisory dependency closure: {included}"));
                }
                ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Filter feature / asset / issue").char_limit(128));
                let q=self.query.to_lowercase();
                egui::ScrollArea::vertical().id_salt("fc1b-evidence").max_height(300.).show(ui,|ui|{
                    for i in r.issues.iter().filter(|i|format!("{} {} {}",i.code,i.source,i.detail).to_lowercase().contains(&q)).take(200){
                        ui.colored_label(if i.reviewed||i.resolved{egui::Color32::LIGHT_BLUE}else{egui::Color32::YELLOW},format!("{} {} · {} · {}",if i.resolved{"Resolved"}else if i.reviewed{"Reviewed"}else{"Open"},i.code,i.source,i.detail));
                    }
                    for w in r.witnesses.iter().filter(|w|format!("{} {} {}",w.feature,w.source,w.location).to_lowercase().contains(&q)).take(200){
                        ui.horizontal_wrapped(|ui|{ui.strong(&w.feature);ui.label(format!("{} · {}",w.source,w.location));
                            if w.source.starts_with("assets/")&&ui.small_button("Locate").clicked(){
                                let url=format!("db://{}",w.source);
                                if env.ctx.asset(&url).is_some(){env.ctx.selection.set(crate::application::Selection::Asset(url));env.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("assets".into()));}
                            }});
                    }
                });
                ui.weak("Only first 200 matching findings and witnesses displayed. Copy JSON for all references, module edges, exclusions and exact hashes. Snapshot may be stale after edits; rescan.");
            }
        });
        #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("fc1b-header"),collapse.header_response.rect));
        let _=collapse;
    }
}

#[cfg(test)]
#[test]
#[ignore = "paired Windows host requires exact Engine tool and pinned Node/TypeScript paths"]
fn fc1b_native_panel_actual_host(){
    use crate::{application::{EditorContext,profile::EditorProfile},infrastructure::fs_repos::{ProjectPaths,FsSceneRepository,FsAssetRepository},domain::asset::AssetTypeTable,extension::registry::Registries};
    let root=crate::extension::sdk::TestRoot::create().unwrap();
    std::fs::create_dir_all(root.0.join("assets")).unwrap();
    let scene=root.0.join("assets/Scene.scene");
    let raw=r#"{"root":1,"nodes":{"1":{"components":[{"type_id":"cc.Button","enabled":false,"props":{}}]}}}"#;
    std::fs::write(&scene,raw).unwrap();
    let paths=ProjectPaths{root:root.0.clone()};
    let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:AssetTypeTable::default(),max_entries:100}));
    ctx.feature_discovery_host=Some(std::sync::Arc::new(crate::infrastructure::feature_discovery::Host));
    let before=ctx.scene.clone();let reg=Registries::default();let gui=egui::Context::default();gui.global_style_mut(|s|s.animation_time=0.);
    let mut panel=FeatureDiscoveryView::default();
    let frame=|ctx:&mut EditorContext,panel:&mut FeatureDiscoveryView,events:Vec<egui::Event>|{
        let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1000.,800.))),focused:true,events,..Default::default()},|ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
    };
    let click=|ctx:&mut EditorContext,panel:&mut FeatureDiscoveryView,id:&str|{
        let pos=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new(id))).expect("FC1b button visible").center();
        frame(ctx,panel,vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,panel,vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE}]);}
        frame(ctx,panel,vec![]);
    };
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    click(&mut ctx,&mut panel,"fc1b-header");for _ in 0..20{frame(&mut ctx,&mut panel,vec![]);}
    click(&mut ctx,&mut panel,"fc1b-scan");
    let start=std::time::Instant::now();
    while panel.pending.is_some()&&start.elapsed()<Duration::from_secs(120){std::thread::sleep(Duration::from_millis(20));frame(&mut ctx,&mut panel,vec![]);}
    let report=panel.result.expect(&format!("FC1b host: {:?}",panel.message)).report;
    assert_eq!(report.version,2);assert!(report.semantic.is_some()&&report.closure.is_some());assert!(report.required.iter().any(|f|f=="input-ui"));assert!(report.required.iter().any(|f|f=="serialized-events"));assert!(!report.complete&&!report.build_qualified&&report.conflict.is_none());
    assert_eq!(std::fs::read_to_string(scene).unwrap(),raw);assert!(!root.0.join("settings").exists());assert_eq!(ctx.scene,before);assert!(ctx.history.is_empty());
}
