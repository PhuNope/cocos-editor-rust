use crate::{application::{asset_bundles::{BundleConfig,BundleDefinition,BundleReport,build_report},recent_assets::RecentAsset,Selection},
    extension::api::{Panel,PanelEnv},infrastructure::asset_bundles::{BundleDocument,BundleStore}};
use egui::Ui;
#[derive(Default)]
pub struct BundlePanel{
    loaded:Option<BundleDocument>,draft:BundleConfig,report:Option<Result<BundleReport,String>>,
    name:String,selected_bundle:String,selected_asset:String,search:String,message:String,initialized:bool,
    ab_draft:String,ab_saved:String,ab_report:Option<serde_json::Value>,ab_request:Option<String>,
    ab_job:Option<(std::path::PathBuf,std::sync::mpsc::Receiver<Result<(serde_json::Value,String),String>>)>
}
impl BundlePanel{
    fn store(ctx:&crate::application::EditorContext)->Result<BundleStore,String>{
        let path=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project filesystem unavailable")?;
        Ok(BundleStore::new(path))
    }
    fn load(&mut self,ctx:&crate::application::EditorContext){
        self.report=None;
        match Self::store(ctx).and_then(|s|s.load()){
            Ok(doc)=>{self.draft=doc.config.clone();
                let ab=doc.addressables.clone().unwrap_or_default();self.ab_draft=serde_json::to_string_pretty(&ab).unwrap_or_default();self.ab_saved=self.ab_draft.clone();self.ab_report=None;self.ab_request=None;
                self.loaded=Some(doc);self.message="Loaded bundle metadata".into();},
            Err(e)=>{self.loaded=None;self.message=e;}
        }
    }
}
impl Panel for BundlePanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;
        if !self.initialized{self.load(ctx);self.initialized=true;}
        ui.heading("Asset Bundles · Dependency Report");
        if ui.button("Open Addressables Build Window").clicked(){ctx.post("open-panel",serde_json::json!({"panel":"addressables"}));}
        ui.label("Planning metadata and saved references only. Does not package runtime bundles or prove an asset can be deleted.");
        let dirty=self.loaded.as_ref().is_some_and(|d|d.config!=self.draft);
        let ab_dirty=self.ab_draft!=self.ab_saved;
        if let Some((root,job))=&self.ab_job{
            let result=job.try_recv();
            match result{
                Ok(r)=>{let current=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned()));
                    if current.as_ref()==Some(root)&&!dirty&&!ab_dirty{match r{Ok((v,request))=>{self.ab_report=Some(v);self.ab_request=Some(request);self.message="AB1 source-only layout ready".into();},Err(e)=>self.message=e,}}
                    self.ab_job=None;},
                Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.ab_job=None;self.message="AB1 worker ended without evidence".into();},
                Err(std::sync::mpsc::TryRecvError::Empty)=>ui.ctx().request_repaint_after(std::time::Duration::from_millis(150)),
            }
        }
        ui.horizontal_wrapped(|ui|{
            if ui.button(if dirty||ab_dirty{"Discard draft / Reload"}else{"Reload metadata"}).clicked(){self.load(ctx);}
            if ui.add_enabled(self.loaded.is_some()&&dirty&&!ab_dirty&&!ctx.asset_identity_busy()&&self.ab_job.is_none(),egui::Button::new("Save Bundle Definitions")).clicked(){
                let result=Self::store(ctx).and_then(|s|s.save(self.loaded.as_ref().unwrap(),&self.draft,ctx.assets_repo()));
                match result{Ok(doc)=>{self.loaded=Some(doc);self.report=None;self.message="Bundle definitions saved".into();},Err(e)=>self.message=e}
            }
            let audit=ui.add_enabled(self.loaded.is_some(),egui::Button::new("Audit Draft"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("bundle-audit-draft"),audit.rect));
            if audit.clicked(){self.report=Some(build_report(ctx.assets_repo(),&self.draft));}
        });
        ui.weak(if dirty{"Unsaved draft: report uses draft when refreshed."}else{"Saved definitions (main is the implicit default)."});
        if !self.message.is_empty(){ui.label(&self.message);}
        if self.loaded.is_none(){return}
        let mut changed=false;
        let mut ids=vec!["main".to_owned()];ids.extend(self.draft.bundles.iter().map(|b|b.id.clone()));
        if !ids.contains(&self.selected_bundle){self.selected_bundle="main".into();}
        ui.horizontal_wrapped(|ui|{
            ui.label("New bundle");ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("level-pack"));
            let folder=match ctx.selection.current(){Selection::Asset(u)=>ctx.asset(u).filter(|a|a.is_dir&&!a.editor_only&&a.url!="db://assets").cloned(),_=>None};
            if ui.add_enabled(folder.is_some()&&!self.name.trim().is_empty(),egui::Button::new("Add selected folder")).clicked(){
                let f=folder.unwrap();
                let candidate=BundleDefinition{id:self.name.trim().into(),root:RecentAsset{uuid:f.uuid,url:f.url},dependencies:vec![]};
                let mut next=self.draft.clone();next.bundles.push(candidate.clone());
                match next.validate(ctx.assets_repo()){Ok(())=>{self.draft=next;self.selected_bundle=candidate.id;self.name.clear();changed=true;},Err(e)=>self.message=e}
            }
        });
        egui::ComboBox::from_id_salt("bundle-definition").selected_text(&self.selected_bundle).show_ui(ui,|ui|{
            for id in &ids{ui.selectable_value(&mut self.selected_bundle,id.clone(),id);}
        });
        if self.selected_bundle!="main"{
            if let Some(bundle)=self.draft.bundles.iter().find(|b|b.id==self.selected_bundle){ui.weak(format!("Saved root: {} ({})",bundle.root.url,bundle.root.uuid));}
            if ui.button("Remove selected definition (not asset files)").clicked(){
                self.draft.bundles.retain(|b|b.id!=self.selected_bundle);
                self.draft.main_dependencies.retain(|id|id!=&self.selected_bundle);
                for b in &mut self.draft.bundles{b.dependencies.retain(|id|id!=&self.selected_bundle);}
                self.selected_bundle="main".into();changed=true;
            }
        }
        let dependencies=if self.selected_bundle=="main"{&mut self.draft.main_dependencies}else{&mut self.draft.bundles.iter_mut().find(|b|b.id==self.selected_bundle).unwrap().dependencies};
        ui.horizontal_wrapped(|ui|{
            ui.label("Declared dependencies:");
            for id in ids.iter().filter(|id|*id!=&self.selected_bundle){
                let mut on=dependencies.contains(id);
                if ui.checkbox(&mut on,id).changed(){if on{dependencies.push(id.clone());dependencies.sort();}else{dependencies.retain(|d|d!=id);}changed=true;}
            }
        });
        if changed{self.report=None;self.ab_report=None;self.ab_request=None;}
        ui.collapsing("AB1 · Addressable groups & .data layout (advisory)",|ui|{
            ui.weak("Saved v2 bundle metadata, UUID address/labels, collector rules, 3 archive modes. AB1 plans only. AB2 host CLI stages actual .data from sealed GD15/FC4 exports. AB4 host CLI seals an archive-backed WebGL2 player; Open the Addressables Build Window for actual AB5 builds.");
            let busy=ctx.asset_identity_busy()||self.ab_job.is_some();
            let parsed=serde_json::from_str::<crate::domain::content_addressables::planner::Settings>(&self.ab_draft);
            if let Ok(mut cfg)=parsed{
                if let Some(p)=cfg.profiles.iter_mut().find(|p|p.id==cfg.selected){
                    use crate::domain::content_addressables::planner::PackingMode;
                    let previous=p.packing_mode;
                    ui.horizontal_wrapped(|ui|{ui.label(format!("Profile: {}",p.id));
                        ui.radio_value(&mut p.packing_mode,PackingMode::PerBundle,"Per Bundle (Default)");
                        ui.radio_value(&mut p.packing_mode,PackingMode::PackAll,"Pack All");
                        ui.radio_value(&mut p.packing_mode,PackingMode::Custom,"Custom");
                    });
                    if previous!=p.packing_mode{
                        if p.packing_mode!=PackingMode::Custom&&!p.archive_groups.is_empty(){self.message="AB1 non-custom mode cannot hide archive groups. Clear groups explicitly in draft or keep Custom.".into();}
                        else if let Ok(raw)=serde_json::to_string_pretty(&cfg){self.ab_draft=raw;self.ab_report=None;self.ab_request=None;}
                    }
                }
            }
            ui.weak("Edit named profiles, archiveGroups {id,bundleIds}, selectedBundles, policies and entries in detached JSON. Collect adds missing addresses without renaming existing ones. Default profile uses PerBundle.");
            if ui.add(egui::TextEdit::multiline(&mut self.ab_draft).code_editor().desired_rows(9).desired_width(f32::INFINITY)).changed(){self.ab_report=None;self.ab_request=None;}
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(!busy,egui::Button::new("Collect Draft Rules")).clicked(){
                    let result=(||{let meta:crate::domain::content_addressables::planner::Settings=serde_json::from_str(&self.ab_draft).map_err(|e|e.to_string())?;
                        let report=build_report(ctx.assets_repo(),&self.draft)?;
                        let collected=crate::application::addressables::collect(&self.draft,&meta,&report)?;
                        serde_json::to_string_pretty(&collected).map_err(|e|e.to_string())})();
                    match result{Ok(raw)=>{self.ab_draft=raw;self.ab_report=None;self.ab_request=None;self.message="AB1 collected detached entries; Save to persist".into();},Err(e)=>self.message=e}
                }
                if ui.add_enabled(!busy,egui::Button::new("Save AB1 + Bundle Definitions")).clicked(){
                    let result=(||{let meta=serde_json::from_str(&self.ab_draft).map_err(|e|e.to_string())?;
                        Self::store(ctx)?.save_addressables(self.loaded.as_ref().ok_or("AB1 settings unavailable")?,&self.draft,&meta,ctx.assets_repo())})();
                    match result{Ok(doc)=>{self.loaded=Some(doc);self.ab_saved=self.ab_draft.clone();self.ab_report=None;self.ab_request=None;self.report=None;self.message="AB1 saved (v1 backup retained if migrated)".into();},Err(e)=>self.message=e}
                }
                let saved=self.loaded.as_ref().is_some_and(|d|d.addressables.is_some()&&d.config==self.draft)&&self.ab_draft==self.ab_saved;
                if ui.add_enabled(!busy&&saved,egui::Button::new("Analyze Saved AB1 Layout")).clicked(){
                    if let Some(root)=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())){
                        let (tx,rx)=std::sync::mpsc::channel();self.ab_job=Some((root.clone(),rx));self.ab_report=None;self.ab_request=None;
                        let types=ctx.asset_types.clone();
                        std::thread::spawn(move||{let repo=crate::infrastructure::fs_repos::FsAssetRepository{paths:crate::infrastructure::fs_repos::ProjectPaths{root},types,max_entries:20_000};
                            let _=tx.send(crate::infrastructure::addressables::plan_saved_with_request(&repo));});
                    }
                }
                if self.ab_job.is_some(){ui.spinner();}
            });
            ui.weak("AB3 browser provider: FullFile downloads an entire verified archive; Range is explicitly partial. AB4 player uses the provider explicitly; existing loose Build remains separate; use the Addressables Build Window.");
            if ui.button("Copy default AB3 delivery policy JSON").clicked(){
                ui.ctx().copy_text(serde_json::to_string_pretty(&crate::domain::content_addressables::network_policy::NetworkPolicy::default()).unwrap_or_default());
            }
            if let Some(v)=&self.ab_report{
                ui.strong(format!("{} logical bundles · {} planned .data archives · {} source bytes (not packed size)",v["summary"]["logicalBundles"],v["summary"]["physicalArchives"],v["summary"]["sourceBytes"]));
                if let Some(rows)=v["archives"].as_array(){for row in rows{ui.label(format!("{} · {}",row["alias"].as_str().unwrap_or("?"),row["bundleIds"]));}}
                if let Some(raw)=&self.ab_request{if ui.button("Copy exact AB2 input request JSON").clicked(){ui.ctx().copy_text(raw.clone());}}
                if ui.button("Copy AB1 Plan JSON").clicked(){ui.ctx().copy_text(serde_json::to_string_pretty(v).unwrap_or_default());}
            }
        });
        ui.separator();
        let Some(report)=&self.report else{ui.weak("Audit Draft to inspect the current saved-file dependency graph.");return};
        let report=match report{Ok(r)=>r,Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,e);return;}};
        ui.label(&report.coverage);
        ui.horizontal_wrapped(|ui|{
            ui.strong(format!("{} assets · {} parsed sources · {} edges · {} issues",report.assets.len(),report.parsed_sources,report.edges.len(),report.issues.len()));
            if ui.button("Copy JSON Report").clicked(){match report.json(){Ok(json)=>ui.ctx().copy_text(json),Err(e)=>self.message=e}}
            #[cfg(windows)]
            if ui.button("Export JSON…").clicked(){
                let result=(||->Result<Option<std::path::PathBuf>,String>{
                    let Some(path)=crate::infrastructure::layout_file::choose_bundle_report_file()?else{return Ok(None)};
                    let root=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project filesystem unavailable")?;
                    crate::infrastructure::asset_bundles::export_report(&root,&path,report)?;Ok(Some(path))
                })();
                match result{Ok(Some(p))=>self.message=format!("Exported {}",p.display()),Ok(None)=>{},Err(e)=>self.message=e}
            }
        });
        egui::ScrollArea::vertical().id_salt("bundle-summary").max_height(145.).show(ui,|ui|{
            for b in &report.bundles{ui.label(format!("{} · {} files · {} source bytes · {}",b.id,b.assets,b.source_bytes,b.root));}
            for e in &report.bundle_edges{
                let text=format!("{} → {} · {} refs · {}",e.from,e.to,e.references,if e.declared_access{"declared access"}else{"UNDECLARED"});
                if e.declared_access{ui.label(text);}else{ui.colored_label(egui::Color32::YELLOW,text);}
            }
        });
        ui.strong("Diagnostics");
        egui::ScrollArea::vertical().id_salt("bundle-diagnostics").max_height(170.).show(ui,|ui|{
            if report.issues.is_empty(){ui.weak("No issues in the covered saved sources. Not a safe-delete guarantee.");}
            for i in &report.issues{ui.label(format!("{} · {}",i.kind,i.owner));ui.weak(&i.detail);}
        });
        ui.separator();
        ui.strong("Asset dependency closure");
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Filter asset URL / UUID"));
        let q=self.search.to_lowercase();
        egui::ComboBox::from_id_salt("bundle-report-asset").selected_text(report.assets.iter().find(|a|a.uuid==self.selected_asset).map_or("Select asset",|a|a.url.as_str())).show_ui(ui,|ui|{
            for a in report.assets.iter().filter(|a|a.url.to_lowercase().contains(&q)||a.uuid.contains(&q)).take(400){
                ui.selectable_value(&mut self.selected_asset,a.uuid.clone(),&a.url);
            }
        });
        let mut locate=false;
        if report.assets.iter().any(|a|a.uuid==self.selected_asset){
            let reach=report.reachable(&self.selected_asset);
            let incoming=report.edges.iter().filter(|e|e.to==self.selected_asset).count();
            let outgoing=report.edges.iter().filter(|e|e.from==self.selected_asset).count();
            ui.horizontal_wrapped(|ui|{ui.label(format!("{incoming} incoming · {outgoing} outgoing · {} reachable",reach.len()));locate=ui.button("Locate").clicked();});
            egui::ScrollArea::vertical().id_salt("bundle-closure").max_height(170.).show(ui,|ui|{
                for a in report.assets.iter().filter(|a|reach.contains(&a.uuid)){ui.label(format!("{} · {}",a.bundle,a.url));}
            });
        }
        if locate{
            match ctx.assets_repo().scan().and_then(|assets|{
                let entry=report.assets.iter().find(|a|a.uuid==self.selected_asset).ok_or("Report selection missing")?;
                crate::application::filesystem::resolve_entry(&RecentAsset{uuid:entry.uuid.clone(),url:entry.url.clone()},&assets,ctx.assets_repo().identity_migrated())
                    .map(|a|a.url.clone()).ok_or_else(||"Selected asset unavailable".into())
            }){
                Ok(url)=>{ctx.refresh_assets();ctx.selection.set(Selection::Asset(url.clone()));crate::presentation::ping::ping_asset(ui.ctx(),&url);},
                Err(e)=>self.message=e
            }
        }
    }
}
#[cfg(test)]
#[test]
fn bundle_panel_audit_button_builds_report_without_saving_metadata(){
    use crate::infrastructure::layout_save_fixture::LayoutSaveFixture;
    use crate::application::EditorContext;
    use egui::{Event,Id,Modifiers,PointerButton,Pos2,RawInput,Rect};
    let fixture=LayoutSaveFixture::new();let mut ctx=fixture.open();
    let original=fixture.bytes();
    let gui=egui::Context::default();let mut panel=BundlePanel::default();let reg=crate::extension::registry::Registries::default();
    let frame=|ctx:&mut EditorContext,panel:&mut BundlePanel,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1100.,900.))),focused:true,events,..Default::default()},
            |ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
    };
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    let pos=gui.data(|d|d.get_temp::<Rect>(Id::new("bundle-audit-draft"))).unwrap().center();
    frame(&mut ctx,&mut panel,vec![Event::PointerMoved(pos)]);
    for pressed in [true,false]{frame(&mut ctx,&mut panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
    let report=panel.report.as_ref().unwrap().as_ref().unwrap();
    assert!(report.edges.iter().any(|e|e.to==crate::domain::asset::uuid_for_url("db://assets/crystal.mesh")));
    assert!(!fixture.root().join("settings/asset-bundles.json").exists());
    assert_eq!(fixture.bytes(),original);
}
