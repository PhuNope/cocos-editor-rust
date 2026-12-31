//! Native read-only GD19 panel. A detached worker hashes bounded files;
//! cancelling/hiding the panel cannot publish or execute a build.
use crate::{application::{
    build::BuildControl, production_readiness::{self,Report,State},UiRequest,
},extension::api::{Panel,PanelEnv}};
use std::sync::mpsc::{self,Receiver,TryRecvError};
struct Pending{rx:Receiver<Result<Report,String>>,control:BuildControl}
#[derive(Default)]
pub struct ProductionReadinessPanel{
    report:Option<Report>,
    pending:Option<Pending>,
    message:String,
}
impl ProductionReadinessPanel{
    fn start(&mut self,ctx:&crate::application::EditorContext){
        if self.pending.is_some(){return}
        self.report=None;self.message.clear();
        match production_readiness::capture(ctx){
            Ok((health,request))=>{
                let control=BuildControl::default();let worker_control=control.clone();
                let (tx,rx)=mpsc::channel();
                match std::thread::Builder::new().name("cocos-production-readiness".into()).spawn(move||
                    {let _=tx.send(production_readiness::inspect(health,request,&worker_control));}){
                    Ok(_)=>{self.pending=Some(Pending{rx,control});self.message="Reading saved export evidence…".into();}
                    Err(e)=>self.message=e.to_string(),
                }
            }
            Err(e)=>self.message=e,
        }
    }
    fn poll(&mut self){
        if let Some(p)=&self.pending{
            let cancelled=p.control.is_cancelled();
            match p.rx.try_recv(){
                Ok(r)=>{
                    self.pending=None;
                    if cancelled{self.message="Audit cancelled.".into();return}
                    match r{
                        Ok(r)=>{self.report=Some(r);self.message="Snapshot captured. Re-run after changes.".into();}
                        Err(e)=>self.message=e,
                    }
                }
                Err(TryRecvError::Disconnected)=>{self.pending=None;self.message="Audit worker stopped.".into();}
                Err(TryRecvError::Empty)=>{}
            }
        }
    }
}
impl Drop for ProductionReadinessPanel{
    fn drop(&mut self){if let Some(p)=&self.pending{p.control.cancel();}}
}
impl Panel for ProductionReadinessPanel{
    fn on_hidden(&mut self){if let Some(p)=&self.pending{p.control.cancel();}}
    fn ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        self.poll();
        if self.pending.is_some(){ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));}
        ui.heading("Production Readiness · GD19");
        ui.weak("Read-only Windows-first qualification snapshot. Does not save, build, launch, deploy or certify a release.");
        ui.horizontal_wrapped(|ui|{
            let idle=self.pending.is_none()&&!env.ctx.asset_identity_busy()&&env.ctx.prefab_edit_url().is_none();
            let run=ui.add_enabled(idle,egui::Button::new("Run Readiness Audit"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("gd19-readiness-run"),run.rect));
            if run.clicked(){self.start(env.ctx);}
            if let Some(p)=&self.pending{if ui.button("Cancel audit").clicked(){p.control.cancel();self.message="Cancel requested…".into();}}
            if let Some(r)=&self.report{
                if ui.button("Copy JSON Snapshot").clicked(){
                    match r.json(){Ok(s)=>ui.ctx().copy_text(s),Err(e)=>self.message=e}
                }
            }
            if ui.button("Project Health").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel("project-health".into()));}
            if ui.button("Build").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel("build".into()));}
        });
        if !self.message.is_empty(){ui.label(&self.message);}
        let Some(r)=&self.report else{return};
        ui.separator();
        ui.strong(format!("Overall: {}",r.overall));
        ui.weak("Point-in-time evidence only. Even matched exports do not attest current Engine provenance or actual runtime/device acceptance.");
        egui::ScrollArea::vertical().show(ui,|ui|{
            ui.heading("Next actions");
            for action in &r.next_actions{ui.label(format!("• {action}"));}
            ui.heading("Saved export evidence");
            if let Some(e)=&r.evidence.input_problem{ui.colored_label(egui::Color32::LIGHT_RED,e);}
            if r.evidence.exports.is_empty(){ui.label("No saved export presets. Add a Release preset in Build.");}
            for e in &r.evidence.exports{
                ui.group(|ui|{
                    ui.horizontal_wrapped(|ui|{
                        ui.strong(&e.preset.id);
                        ui.label(format!("{:?} · WebGL2",e.preset.mode));
                        status(ui,e.state);
                    });
                    ui.label(&e.detail);
                    if let (Some(bytes),Some(files))=(e.bytes,e.files){ui.label(format!("{files} files · {bytes} sealed bytes"));}
                    if let Some(digest)=&e.receipt_sha256{ui.label(format!("Receipt SHA-256: {digest}"));}
                });
            }
            ui.heading("Project health at capture");
            ui.label(format!("{} assets · {} parsed dependency sources · {} errors · {} omitted",
                r.health.assets,r.health.dependency_sources,r.health.items.iter().filter(|i|i.level=="error").count(),r.health.omitted));
            for finding in &r.health.items{
                ui.horizontal_wrapped(|ui|{
                    ui.colored_label(if finding.level=="error"{egui::Color32::LIGHT_RED}else if finding.level=="info"{egui::Color32::LIGHT_BLUE}else{egui::Color32::YELLOW},
                        format!("{} · {}",finding.level,finding.area));ui.label(&finding.message);
                    if let Some(panel)=&finding.panel{if ui.small_button("Open tools").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel(panel.clone()));}}
                });
            }
            ui.heading("Capability and qualification boundaries");
            for c in &r.capabilities{
                ui.group(|ui|{ui.horizontal_wrapped(|ui|{ui.strong(c.id);status(ui,c.state);});ui.label(c.detail);});
            }
        });
    }
}
fn status(ui:&mut egui::Ui,state:State){
    let tint=match state {
        State::Invalid|State::Missing|State::Stale=>egui::Color32::LIGHT_RED,
        State::Unqualified|State::Consistent=>egui::Color32::YELLOW,
        State::Unavailable=>egui::Color32::GRAY,
        State::InScope|State::SessionMatched=>egui::Color32::LIGHT_BLUE,
    };
    ui.colored_label(tint,state.label());
}
#[cfg(test)]
#[test]
fn gd19_native_audit_runs_read_only_and_never_claims_release_ready(){
    use crate::{application::{EditorContext,profile::EditorProfile},infrastructure::fs_repos::{ProjectPaths,FsSceneRepository,FsAssetRepository},
        domain::asset::AssetTypeTable,extension::registry::Registries};
    let root=crate::extension::sdk::TestRoot::create().unwrap();
    std::fs::create_dir_all(root.0.join("assets")).unwrap();
    let paths=ProjectPaths{root:root.0.clone()};
    let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),
        Box::new(FsAssetRepository{paths,types:AssetTypeTable::default(),max_entries:100}));
    let reg=Registries::default();let initial=ctx.scene.clone();
    let gui=egui::Context::default();let mut panel=ProductionReadinessPanel::default();
    let frame=|ctx:&mut EditorContext,panel:&mut ProductionReadinessPanel,events:Vec<egui::Event>|{
        let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1000.,800.))),
            focused:true,events,..Default::default()},|ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));
        out.textures_delta.clear();
    };
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    let pos=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new("gd19-readiness-run"))).unwrap().center();
    frame(&mut ctx,&mut panel,vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true,false]{frame(&mut ctx,&mut panel,vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,
        pressed,modifiers:egui::Modifiers::NONE}]);}
    let limit=std::time::Instant::now()+std::time::Duration::from_secs(10);
    while panel.report.is_none()&&panel.pending.is_some(){
        assert!(std::time::Instant::now()<limit);
        std::thread::sleep(std::time::Duration::from_millis(10));frame(&mut ctx,&mut panel,vec![]);
    }
    let report=panel.report.as_ref().expect(&panel.message);
    assert_eq!(report.overall,"blocked");assert!(report.evidence.exports.is_empty());
    assert!(report.capabilities.iter().any(|v|v.state==State::Unqualified));
    assert_eq!(ctx.scene,initial);assert!(ctx.history.is_empty());
    assert!(!root.0.join("settings").exists());assert!(!root.0.join("build").exists());
    let json=report.json().unwrap();assert!(json.contains("await")||json.contains("qualification"));assert!(json.contains("\"overall\": \"blocked\""));
}
