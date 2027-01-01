//! FC2 named drafts and Engine-owned feature tree; explicit FC3 saved export intent.
use crate::{domain::feature_profiles::{self as model,Catalog,Profile,Profiles,ProfilesDocument,Snapshot},extension::api::{Panel,PanelEnv}};
use std::{path::PathBuf,sync::mpsc::{self,Receiver},time::Duration};
enum Work{Catalog(Catalog),Plan(Snapshot,bool)}
#[derive(Default)]
pub struct FeatureBuildProfilesPanel{
    root:Option<PathBuf>,base:Option<ProfilesDocument>,draft:Profiles,catalog:Option<Catalog>,
    snapshot:Option<Snapshot>,verified:bool,pending:Option<Receiver<Result<Work,String>>>,message:String,new_id:String,query:String,conflict_only:bool,
}
impl FeatureBuildProfilesPanel{
    fn reload(&mut self,root:&std::path::Path,host:&dyn crate::application::feature_profiles::FeatureProfilesHost){
        match host.load(root){Ok(doc)=>{self.draft=doc.config.clone();self.base=Some(doc);self.snapshot=None;self.verified=false;self.message="Saved profiles loaded".into();},Err(e)=>{self.base=None;self.message=e;self.snapshot=None;}}
    }
    fn current(&self)->Option<&Profile>{let id=self.draft.selected.as_ref()?;self.draft.profiles.iter().find(|p|&p.id==id)}
    fn current_snapshot(&self)->Option<&Snapshot>{
        self.snapshot.as_ref().filter(|s|self.current()==Some(&s.receipt.profile)&&self.catalog.as_ref().is_some_and(|c|c.fingerprint==s.receipt.catalog_fingerprint))
    }
    fn launch(&mut self,ctx:&crate::application::EditorContext,verify:bool){
        if let (Some(host),Some(root),Some(c),Some(p))=(ctx.feature_profiles_host.clone(),self.root.clone(),self.catalog.clone(),self.current().cloned()){
            if let Err(e)=c.validate_profile(&p){self.message=e;return}
            let expected=if verify{let Some(s)=self.current_snapshot()else{return};Some(s.receipt.cache_key.clone())}else{None};
            let (tx,rx)=mpsc::channel();self.pending=Some(rx);self.message.clear();self.verified=false;
            std::thread::spawn(move||{let r=host.evaluate(&root,&p,&c,expected.as_deref()).map(|s|Work::Plan(s,verify));let _=tx.send(r);});
        }
    }
}
impl Panel for FeatureBuildProfilesPanel{
    fn ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        ui.heading("FC2 / FC3 · Feature Build Profiles");
        ui.weak("Engine catalog is authoritative. FC3 supports a checked WebGL2 managed export subset. Device and asset/native clipping are separate. Save a GD15 export preset before evaluating.");
        let root=env.ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned()));
        if self.root!=root{
            *self=Self::default();self.root=root.clone();
            if let (Some(host),Some(root))=(env.ctx.feature_profiles_host.clone(),root.as_ref()){self.reload(root,host.as_ref());}
        }
        if let Some(rx)=&self.pending{match rx.try_recv(){
            Ok(Ok(Work::Catalog(c)))=>{self.catalog=Some(c);self.snapshot=None;self.verified=false;self.pending=None;self.message="Engine catalog loaded".into();}
            Ok(Ok(Work::Plan(s,verified)))=>{self.snapshot=Some(s);self.verified=verified;self.pending=None;self.message=if verified{"Snapshot still matches exact captured inputs".into()}else{"Advisory snapshot calculated".into()};}
            Ok(Err(e))=>{self.message=e;self.snapshot=None;self.verified=false;self.pending=None;}
            Err(mpsc::TryRecvError::Disconnected)=>{self.pending=None;self.snapshot=None;self.verified=false;self.message="FC2 host disconnected".into();}
            Err(mpsc::TryRecvError::Empty)=>{ui.spinner();ui.ctx().request_repaint_after(Duration::from_millis(100));}
        }}
        if let Some(intent)=&env.ctx.build_options.feature_profile_snapshot{
            ui.colored_label(egui::Color32::YELLOW,intent.reject());ui.monospace(&intent.cache_key);
            if ui.button("Clear clipping intent").clicked(){env.ctx.build_options.feature_profile_snapshot=None;}
            if ui.button("Open saved Build Queue").clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("build".into()));}
        }
        let available=env.ctx.feature_profiles_host.is_some()&&self.pending.is_none()&&!env.ctx.asset_identity_busy();
        ui.horizontal_wrapped(|ui|{
            let catalog=ui.add_enabled(available,egui::Button::new("Load / refresh Engine catalog"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("fc2-catalog"),catalog.rect));
            if catalog.clicked(){if let Some(host)=env.ctx.feature_profiles_host.clone(){let(tx,rx)=mpsc::channel();self.pending=Some(rx);self.message.clear();std::thread::spawn(move||{let _=tx.send(host.catalog().map(Work::Catalog));});}}
            if ui.add_enabled(available&&root.is_some(),egui::Button::new("Reload saved profiles (discard draft)")).clicked(){if let (Some(host),Some(root))=(env.ctx.feature_profiles_host.clone(),root.as_ref()){self.reload(root,host.as_ref());}}
            if let Some(c)=&self.catalog{ui.label(format!("{} features · {} targets (not qualified)",c.features.len(),c.targets.len()));}
        });
        if env.ctx.feature_profiles_host.is_none(){ui.weak("Trusted feature planner not configured.");}
        if !self.message.is_empty(){ui.label(&self.message);}
        let Some(c)=self.catalog.clone()else{ui.weak("Uses COCOS_FEATURE_PLAN_TOOL, COCOS_SEMANTIC_NODE and COCOS_SEMANTIC_TYPESCRIPT configured on the host.");return};
        ui.monospace(format!("Catalog {}",c.catalog_sha256));
        if self.base.is_none(){ui.weak("Reload the saved profile document before editing.");return;}
        let old_draft=self.draft.clone();
        ui.add_enabled_ui(available,|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.add(egui::TextEdit::singleline(&mut self.new_id).hint_text("new-profile-id").char_limit(40).desired_width(140.));
                let can=model::slug(&self.new_id)&&self.draft.profiles.len()<model::MAX_PROFILES&&!self.draft.profiles.iter().any(|p|p.id==self.new_id);
                let add=ui.add_enabled(can,egui::Button::new("Add profile"));
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("fc2-add"),add.rect));
                if add.clicked(){match c.new_profile(self.new_id.clone()){Ok(p)=>{self.draft.selected=Some(p.id.clone());self.draft.profiles.push(p);self.new_id.clear();},Err(e)=>self.message=e}}
                if ui.add_enabled(can&&self.current().is_some(),egui::Button::new("Duplicate selected")).clicked(){if let Some(mut p)=self.current().cloned(){p.id=std::mem::take(&mut self.new_id);p.label=p.id.clone();self.draft.selected=Some(p.id.clone());self.draft.profiles.push(p);}}
            });
            egui::ComboBox::from_id_salt("fc2-selected").selected_text(self.draft.selected.as_deref().unwrap_or("Select profile")).show_ui(ui,|ui|for p in &self.draft.profiles{ui.selectable_value(&mut self.draft.selected,Some(p.id.clone()),format!("{} · {}",p.id,p.label));});
            if let Some(index)=self.draft.profiles.iter().position(|p|Some(&p.id)==self.draft.selected.as_ref()){
                let p=&mut self.draft.profiles[index];
                ui.horizontal_wrapped(|ui|{ui.label("ID");if ui.add(egui::TextEdit::singleline(&mut p.id).char_limit(40)).changed(){self.draft.selected=Some(p.id.clone());}ui.label("Name");ui.add(egui::TextEdit::singleline(&mut p.label).char_limit(80));});
                let before=p.target.clone();
                egui::ComboBox::from_id_salt("fc2-target").selected_text(&p.target).show_ui(ui,|ui|for t in &c.targets{ui.selectable_value(&mut p.target,t.id.clone(),format!("{} / {} (candidate)",t.os,t.backend));});
                if let Some(t)=c.targets.iter().find(|t|t.id==p.target){
                    if before!=p.target{if !t.architectures.contains(&p.architecture){p.architecture=t.architectures[0].clone();}if !t.distributions.contains(&p.distribution){p.distribution=t.distributions[0].clone();}}
                    ui.horizontal_wrapped(|ui|{ui.label("Architecture");egui::ComboBox::from_id_salt("fc2-arch").selected_text(&p.architecture).show_ui(ui,|ui|for a in &t.architectures{ui.selectable_value(&mut p.architecture,a.clone(),a);});
                        ui.label("Distribution");egui::ComboBox::from_id_salt("fc2-dist").selected_text(&p.distribution).show_ui(ui,|ui|for a in t.architecture_distributions.get(&p.architecture).unwrap_or(&t.distributions){ui.selectable_value(&mut p.distribution,a.clone(),a);});});
                    ui.weak(format!("Catalog capabilities: {} · Device qualification: {}",t.capabilities.join(", "),t.qualification));
                }
                ui.horizontal_wrapped(|ui|{ui.label("Mode");for m in &c.modes{ui.radio_value(&mut p.mode,m.clone(),m);}
                    ui.label("Template");egui::ComboBox::from_id_salt("fc2-template").selected_text(&p.template).show_ui(ui,|ui|for t in &c.templates{ui.selectable_value(&mut p.template,t.id.clone(),&t.label);});});
                if let Some(t)=c.templates.iter().find(|t|t.id==p.template){ui.weak(format!("Template enables: {}",t.enable.join(", ")));}
                ui.collapsing("Quality metadata (independent from feature inclusion)",|ui|{
                    egui::ComboBox::from_id_salt("fc2-tier").selected_text(&p.quality.tier).show_ui(ui,|ui|for tier in &c.quality.tiers{ui.selectable_value(&mut p.quality.tier,tier.clone(),tier);});
                    ui.horizontal_wrapped(|ui|{
                        ui.label("Render scale %");ui.add(egui::DragValue::new(&mut p.quality.render_scale_percent).range(c.quality.render_scale_percent[0]..=c.quality.render_scale_percent[1]));
                        ui.label("Particle budget");ui.add(egui::DragValue::new(&mut p.quality.particle_budget).range(c.quality.particle_budget[0]..=c.quality.particle_budget[1]));
                        ui.label("Texture MiB");ui.add(egui::DragValue::new(&mut p.quality.texture_budget_mib).range(c.quality.texture_budget_mib[0]..=c.quality.texture_budget_mib[1]));
                    });ui.weak("Captured for future physical builds, not applied to the existing player.");
                });
                if ui.button("Remove profile from draft (keep existing outputs)").clicked(){self.draft.profiles.remove(index);self.draft.selected=self.draft.profiles.first().map(|p|p.id.clone());}
            }
        });
        if old_draft!=self.draft{self.verified=false;}
        let dirty=self.base.as_ref().is_some_and(|b|b.config!=self.draft);
        let valid=self.draft.validate(Some(&c));
        if let Err(e)=&valid{ui.colored_label(egui::Color32::YELLOW,e);}
        ui.horizontal_wrapped(|ui|{
            let save=ui.add_enabled(available&&dirty&&valid.is_ok(),egui::Button::new("Save profiles"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("fc2-save"),save.rect));
            if save.clicked(){if let (Some(host),Some(root),Some(base))=(env.ctx.feature_profiles_host.clone(),root.as_ref(),self.base.as_ref()){
                match host.save(root,base,&self.draft,&c){Ok(doc)=>{self.base=Some(doc);self.message="Profiles saved; no build started".into();},Err(e)=>self.message=e}
            }}
            if dirty{ui.weak("Unsaved profile draft");}
            let evaluate=ui.add_enabled(available&&self.current().is_some_and(|p|c.validate_profile(p).is_ok()),egui::Button::new("Evaluate draft against saved project"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("fc2-evaluate"),evaluate.rect));
            if evaluate.clicked(){self.launch(env.ctx,false);}
            let verify=ui.add_enabled(available&&self.current_snapshot().is_some(),egui::Button::new("Verify snapshot freshness"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("fc2-verify"),verify.rect));
            if verify.clicked(){self.launch(env.ctx,true);}
        });
        if self.snapshot.is_some()&&self.current_snapshot().is_none(){ui.colored_label(egui::Color32::YELLOW,"Previous plan is stale for this draft or Engine catalog; evaluate again.");}
        let plan=self.current_snapshot().cloned();
        if let Some(s)=&plan{
            let r=&s.receipt;ui.separator();
            ui.label(format!("{} captured files · {} open FC1 findings · {} planner conflicts",r.discovery.files,r.discovery.open_findings,r.conflicts.len()));
            if r.discovery.open_findings!=0{ui.colored_label(egui::Color32::YELLOW,"FC3 compilation will reject unresolved FC1 findings.");}
            if r.profile.target!="web-webgl2"{ui.weak("FC3 only compiles WebGL2 browser; other candidates remain advisory.");}
            ui.monospace(&r.cache_key);ui.weak(if self.verified{"Verified against the most recent explicit scan (may change on disk later)."}else{"Detached snapshot. Verify after asset, settings or tool changes."});
            if let Some(e)=&r.conflict{ui.colored_label(egui::Color32::LIGHT_RED,e);}
            for issue in r.conflicts.iter().take(80){ui.label(format!("{}: {}",issue.root,issue.message));}
            ui.horizontal_wrapped(|ui|{
                if ui.button("Copy advisory snapshot JSON").clicked(){ui.ctx().copy_text(s.raw.clone());}
                let button=ui.add_enabled(available&&!dirty&&r.plan.is_some()&&self.verified,egui::Button::new("Select clipping intent (FC3 saved export)"));
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("fc2-intent"),button.rect));
                if button.clicked(){env.ctx.build_options.feature_profile_snapshot=Some(s.intent());}
            });
        }
        ui.separator();ui.strong("Feature tree / dependency reasons");
        ui.horizontal_wrapped(|ui|{ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Filter feature").char_limit(128));ui.checkbox(&mut self.conflict_only,"Conflicts/unsupported only");});
        let query=self.query.to_lowercase();let only=self.conflict_only;let selected=self.draft.selected.clone();
        if let Some(p)=self.draft.profiles.iter_mut().find(|p|selected.as_ref()==Some(&p.id)){
            let previous=p.selection.clone();
            egui::ScrollArea::vertical().id_salt("fc2-feature-rows").max_height(360.).show(ui,|ui|{
                for f in &c.features{
                    let row=plan.as_ref().and_then(|s|s.receipt.rows.iter().find(|r|r.id==f.id));
                    if !f.id.contains(&query)||only&&!row.is_some_and(|r|!r.supported||r.state=="disabled-required"){continue}
                    ui.group(|ui|{
                        ui.horizontal_wrapped(|ui|{
                            ui.strong(&f.id);
                            let mut value=p.selection.get(&f.id).cloned().unwrap_or_else(||"auto".into());
                            ui.add_enabled_ui(available,|ui|egui::ComboBox::from_id_salt(("fc2-feature",&f.id)).selected_text(&value).show_ui(ui,|ui|{
                                ui.selectable_value(&mut value,"auto".into(),"Auto");for k in &c.policies{ui.selectable_value(&mut value,k.clone(),k);}
                            }));
                            if value=="auto"{p.selection.remove(&f.id);}else{p.selection.insert(f.id.clone(),value);}
                            if let Some(r)=row{
                                let color=if !r.supported||r.state=="disabled-required"{egui::Color32::YELLOW}else if r.included==Some(true){egui::Color32::LIGHT_GREEN}else{egui::Color32::LIGHT_BLUE};
                                ui.colored_label(color,&r.state);
                            }else if f.mandatory{ui.weak("mandatory");}
                        });
                        if !f.requires.is_empty(){ui.weak(format!("Depends on: {}",f.requires.join(", ")));}
                        if let Some(r)=row{
                            if let Some(reason)=&r.unsupported_reason{ui.weak(reason);}
                            for why in r.reasons.iter().take(6){ui.label(format!("{}: {}",why.kind,why.chain.join(" → ")));}
                            for w in &r.witnesses{ui.weak(format!("{} · {}",w.source,w.location));}
                            if r.witness_count>r.witnesses.len(){ui.weak(format!("{} exact discovery witnesses; FC1 report has full inventory",r.witness_count));}
                        }
                    });
                }
            });
            if p.selection!=previous{self.verified=false;}
        }
    }
}

#[cfg(test)]
#[test]
#[ignore="paired Windows host requires exact Engine tool and pinned TypeScript"]
fn fc2_native_profile_pointer_host_and_build_gate(){
    use crate::{application::{EditorContext,profile::EditorProfile},infrastructure::fs_repos::{ProjectPaths,FsSceneRepository,FsAssetRepository},domain::asset::AssetTypeTable,extension::registry::Registries};
    let root=crate::extension::sdk::TestRoot::create().unwrap();
    std::fs::create_dir_all(root.0.join("assets")).unwrap();
    let scene=root.0.join("assets/Main.scene");
    let raw=r#"{"root":1,"nodes":{"1":{"components":[{"type_id":"cc.Button","enabled":false,"props":{}}]}}}"#;
    std::fs::write(&scene,raw).unwrap();
    let paths=ProjectPaths{root:root.0.clone()};let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:AssetTypeTable::default(),max_entries:100}));
    ctx.feature_profiles_host=Some(std::sync::Arc::new(crate::infrastructure::feature_profiles::Host));
    let reg=Registries::default();let gui=egui::Context::default();gui.global_style_mut(|s|s.animation_time=0.);
    let mut panel=FeatureBuildProfilesPanel::default();
    let frame=|ctx:&mut EditorContext,panel:&mut FeatureBuildProfilesPanel,events:Vec<egui::Event>|{
        let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1400.,1000.))),focused:true,events,..Default::default()},|ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
    };
    let click=|ctx:&mut EditorContext,panel:&mut FeatureBuildProfilesPanel,id:&str|{
        let pos=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new(id))).expect("FC2 control visible").center();
        frame(ctx,panel,vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,panel,vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE}]);}
        frame(ctx,panel,vec![]);
    };
    let finish=|ctx:&mut EditorContext,panel:&mut FeatureBuildProfilesPanel|{
        let start=std::time::Instant::now();while panel.pending.is_some()&&start.elapsed()<Duration::from_secs(120){std::thread::sleep(Duration::from_millis(20));frame(ctx,panel,vec![]);}
        assert!(panel.pending.is_none(),"FC2 host timeout");
        frame(ctx,panel,vec![]);frame(ctx,panel,vec![]);
    };
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    click(&mut ctx,&mut panel,"fc2-catalog");finish(&mut ctx,&mut panel);assert!(panel.catalog.is_some(),"{}",panel.message);
    panel.new_id="test-ui".into();frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);click(&mut ctx,&mut panel,"fc2-add");
    assert_eq!(panel.draft.profiles.len(),1);assert!(!root.0.join("settings").exists());
    click(&mut ctx,&mut panel,"fc2-save");assert!(root.0.join("settings/feature-build-profiles.json").is_file(),"{}",panel.message);
    click(&mut ctx,&mut panel,"fc2-evaluate");finish(&mut ctx,&mut panel);let s=panel.snapshot.as_ref().expect(&panel.message);assert!(s.receipt.inputs.required.iter().any(|id|id=="serialized-events"));assert!(!s.receipt.build_qualified);
    click(&mut ctx,&mut panel,"fc2-verify");finish(&mut ctx,&mut panel);assert!(panel.verified,"{}",panel.message);
    click(&mut ctx,&mut panel,"fc2-intent");assert!(ctx.build_options.feature_profile_snapshot.is_some());assert!(ctx.build_options.validate_module_mode().is_err());assert!(ctx.queue_exports(&[]).unwrap_err().contains("FC3"));
    assert_eq!(std::fs::read_to_string(scene).unwrap(),raw);assert!(!root.0.join("build").exists());
    let host=ctx.feature_profiles_host.clone().unwrap();let original=host.load(&root.0).unwrap();
    let mut next=original.config.clone();next.profiles[0].label="new label".into();
    let committed=host.save(&root.0,&original,&next,panel.catalog.as_ref().unwrap()).unwrap();
    assert!(host.save(&root.0,&original,&original.config,panel.catalog.as_ref().unwrap()).is_err());assert_eq!(host.load(&root.0).unwrap().config,committed.config);
}
