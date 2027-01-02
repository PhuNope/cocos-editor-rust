//! AB5 detached Addressables Build Window. Existing BundleStore and Build
//! Queue remain the authorities; no UI-only manifest or fake preview.
use crate::{application::{EditorContext,addressables,asset_bundles::{BundleConfig,BundleDefinition,BundleReport,build_report},addressable_build::{Action,Intent,Output},recent_assets::RecentAsset,Selection},domain::content_addressables::planner::{Settings,Profile,PackingMode,Entry,Collector,AddressRule,ArchiveGroup,DeliveryPolicy,Mode,Scope,Activation,Request},extension::api::{Panel,PanelEnv},infrastructure::{asset_bundles::{BundleDocument,BundleStore},fs_repos::{FsAssetRepository,ProjectPaths}}};
use std::{path::PathBuf,sync::mpsc,time::Duration};
#[derive(Clone)]struct GroupDrag(String);
#[derive(Clone)]struct Analysis{plan:serde_json::Value,request:Request,revision:String,bf6:Option<crate::domain::bundle_feature_stripping::split::Report>}
enum ResultKind{Analysis(Analysis),BundleFeatures(crate::domain::bundle_feature_stripping::discovery::Report),BundleSplit(crate::domain::bundle_feature_stripping::split::Report),BundleCompiled(PathBuf,crate::domain::bundle_feature_stripping::compiled::Report),BundleAdmission(PathBuf,crate::domain::bundle_feature_stripping::admission::Report),BundleBinding(PathBuf,crate::domain::bundle_feature_stripping::addressable_admission::Report),BundleQualification(PathBuf,crate::domain::bundle_feature_stripping::qualification::Report),Output(Output),Retained(Output),Signed(PathBuf,serde_json::Value),Production(PathBuf,serde_json::Value),Migration(Output,serde_json::Value)}
type Worker=mpsc::Receiver<Result<ResultKind,String>>;
#[derive(Default)]
struct UpdateForm{
 base:String,base_pin:String,previous:String,previous_pin:String,candidate:String,candidate_pin:String,request:String,key:String,output:String,ab2_candidates:bool,
}
struct BF8Form{inputs:[String;6],caps:String,samples:u32}
impl Default for BF8Form{fn default()->Self{Self{inputs:Default::default(),caps:"{\n  \"bootEngineRegressionBytes\": 0,\n  \"repeatRequests\": 0\n}".into(),samples:3}}}
#[derive(Default)]
pub struct AddressablesPanel{
    bf8_form:BF8Form,bf8:Option<(PathBuf,crate::domain::bundle_feature_stripping::qualification::Report)>,
    bf0:super::bundle_feature_capabilities::CapabilityView,
    bf1:Option<crate::domain::bundle_feature_stripping::discovery::Report>,bf1_scope:String,bf1_filter:String,
    bf2:Option<crate::domain::bundle_feature_stripping::split::Report>,bf2_mode:String,bf2_filter:String,
    bf3:Option<(PathBuf,crate::domain::bundle_feature_stripping::compiled::Report)>,bf3_compare:Option<bool>,
    bf4:Option<(PathBuf,crate::domain::bundle_feature_stripping::admission::Report)>,bf4_source:String,bf4_pin:String,
    bf5:Option<(PathBuf,crate::domain::bundle_feature_stripping::addressable_admission::Report)>,bf5_source:String,bf5_pin:String,bf5_archive:String,bf5_archive_pin:String,bf6_scope:String,bf6_filter:String,
    root:Option<PathBuf>,loaded:Option<BundleDocument>,cfg:BundleConfig,settings:Settings,report:Option<BundleReport>,
    group:String,asset:String,query:String,generated_groups:Vec<String>,new_group:String,new_profile:String,new_archive:String,preset:String,
    entry_address:String,entry_labels:String,collector_kinds:String,collector_labels:String,collector_rule:Option<AddressRule>,
    selected_entry:String,selected_collector:String,message:String,analysis:Option<Analysis>,worker:Option<Worker>,
    previous:Option<Output>,last:Option<Output>,observed_build_pin:Option<String>,retained:Option<Output>,signed:Option<(PathBuf,serde_json::Value)>,update:UpdateForm,production_name:String,production_key:String,production:Option<(PathBuf,serde_json::Value)>,migration_source:String,migration_pin:String,migration_name:String,migration:Option<(Output,serde_json::Value)>,
}
impl AddressablesPanel{
    fn root(ctx:&EditorContext)->Option<PathBuf>{ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned()))}
    fn dirty(&self)->bool{self.loaded.as_ref().is_some_and(|d|d.config!=self.cfg||d.addressables.as_ref()!=Some(&self.settings))}
    fn saved(&self)->bool{self.loaded.as_ref().is_some_and(|d|d.addressables.is_some()&&!self.dirty())}
    fn changed(&mut self){self.analysis=None;self.bf1=None;self.bf2=None;self.bf3=None;}
    fn refresh_report(&mut self,ctx:&EditorContext){match build_report(ctx.assets_repo(),&self.cfg){Ok(r)=>self.report=Some(r),Err(e)=>{self.report=None;self.message=e;}}}
    fn reload(&mut self,ctx:&EditorContext){
        self.bf1=None;self.bf2=None;self.bf3=None;self.bf4=None;self.bf4_source.clear();self.bf4_pin.clear();self.bf5=None;self.bf5_source.clear();self.bf5_pin.clear();self.bf5_archive.clear();self.bf5_archive_pin.clear();self.bf6_scope.clear();self.bf6_filter.clear();self.bf8=None;self.bf8_form=BF8Form::default();self.root=Self::root(ctx);self.loaded=None;self.report=None;self.analysis=None;self.generated_groups.clear();self.selected_entry.clear();self.selected_collector.clear();
        self.previous=None;self.last=None;self.observed_build_pin=None;self.retained=None;self.signed=None;self.update=UpdateForm::default();self.production=None;self.production_key.clear();self.production_name.clear();self.migration_source.clear();self.migration_pin.clear();self.migration_name.clear();self.migration=None;
        let Some(root)=&self.root else{self.message="No saved project filesystem.".into();return};
        match BundleStore::new(root.clone()).load(){
            Ok(doc)=>{self.cfg=doc.config.clone();self.settings=doc.addressables.clone().unwrap_or_default();self.loaded=Some(doc);self.group="main".into();self.asset.clear();self.message="Detached draft loaded; Save to persist v2 settings.".into();self.refresh_report(ctx);}
            Err(e)=>self.message=e
        }
    }
    fn save(&mut self,ctx:&EditorContext){
        let result=(||{let root=Self::root(ctx).ok_or("Project filesystem unavailable")?;if Some(&root)!=self.root.as_ref(){return Err("Project changed; reload".into())}
            BundleStore::new(root).save_addressables(self.loaded.as_ref().ok_or("Reload before saving")?,&self.cfg,&self.settings,ctx.assets_repo())})();
        match result{Ok(next)=>{self.loaded=Some(next);self.analysis=None;self.bf1=None;self.bf2=None;self.bf3=None;self.message="Addressables saved; Analyze exact saved inputs before building.".into();self.refresh_report(ctx);},Err(e)=>self.message=e}
    }
    fn profile(&self)->Option<&Profile>{self.settings.profiles.iter().find(|p|p.id==self.settings.selected)}
    fn profile_mut(&mut self)->Option<&mut Profile>{let id=self.settings.selected.clone();self.settings.profiles.iter_mut().find(|p|p.id==id)}
    fn groups(&self)->Vec<String>{std::iter::once("main".to_owned()).chain(self.cfg.bundles.iter().map(|b|b.id.clone())).collect()}
    fn set_group(&mut self,id:&str){self.group=id.into();self.asset.clear();self.selected_entry.clear();self.selected_collector.clear();}
    // Drag is a move of physical membership only: never a filesystem move.
    fn assign_group(&mut self,bundle:&str,archive:Option<&str>)->Result<(),String>{
        if !self.groups().iter().any(|b|b==bundle)&&!self.generated_groups.iter().any(|b|b==bundle){return Err("Unknown bundle".into())}
        if archive.is_some_and(|a|!crate::application::export_presets::slug(a)){return Err("Invalid archive name".into())}
        let p=self.profile_mut().ok_or("No profile")?;if p.packing_mode!=PackingMode::Custom{return Err("Select Custom first".into())}
        let mut next=p.archive_groups.clone();for g in &mut next{g.bundle_ids.retain(|b|b!=bundle);}
        if let Some(id)=archive{if let Some(g)=next.iter_mut().find(|g|g.id==id){g.bundle_ids.push(bundle.into());g.bundle_ids.sort();}else{next.push(ArchiveGroup{id:id.into(),bundle_ids:vec![bundle.into()]});}}
        next.retain(|g|!g.bundle_ids.is_empty());next.sort_by(|a,b|a.id.cmp(&b.id));p.archive_groups=next;self.changed();Ok(())
    }
    fn remove_group(&mut self,ctx:&EditorContext){
        if self.group=="main"{return}
        let id=self.group.clone();self.cfg.bundles.retain(|b|b.id!=id);self.cfg.main_dependencies.retain(|b|b!=&id);for b in &mut self.cfg.bundles{b.dependencies.retain(|d|d!=&id)}
        self.settings.collectors.retain(|c|c.bundle_id!=id);
        for p in &mut self.settings.profiles{p.selected_bundles.retain(|b|b!=&id);p.policies.retain(|b|b.bundle_id!=id);if let Some(e)=&mut p.engine_features{e.bundles.retain(|b|b.bundle_id!=id);}for g in &mut p.archive_groups{g.bundle_ids.retain(|b|b!=&id)}p.archive_groups.retain(|g|!g.bundle_ids.is_empty());}
        self.set_group("main");self.refresh_report(ctx);self.changed();
    }
    fn parse_list(raw:&str)->Vec<String>{let mut v:Vec<_>=raw.split(',').map(str::trim).filter(|x|!x.is_empty()).map(str::to_owned).collect();v.sort();v.dedup();v}
    fn analyze(&mut self,ctx:&EditorContext){
        let Some(root)=self.root.clone()else{return};let Some(revision)=self.loaded.as_ref().and_then(BundleDocument::revision)else{return};let types=ctx.asset_types.clone();let preset=self.preset.clone();
        let (tx,rx)=mpsc::channel();self.worker=Some(rx);self.analysis=None;
        std::thread::spawn(move||{let r=(||{let repo=FsAssetRepository{paths:ProjectPaths{root},types,max_entries:20_000};
            let (plan,raw)=crate::infrastructure::addressables::plan_saved_with_request(&repo)?;
            let request:Request=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
            let bf6=if request.config.profiles.iter().find(|p|p.id==request.profile_id).is_some_and(|p|p.engine_features.is_some()){Some(crate::infrastructure::bundle_feature_discovery::plan_split(&repo,&preset,&revision)?)}else{None};
            Ok(ResultKind::Analysis(Analysis{plan,request,revision,bf6}))})();let _=tx.send(r);});
    }
    fn analyze_features(&mut self,ctx:&EditorContext){
        let Some(root)=self.root.clone()else{return};let Some(revision)=self.loaded.as_ref().and_then(BundleDocument::revision)else{return};let types=ctx.asset_types.clone();let preset=self.preset.clone();
        let (tx,rx)=mpsc::channel();self.worker=Some(rx);self.bf1=None;self.bf2=None;self.bf3=None;
        std::thread::spawn(move||{let repo=FsAssetRepository{paths:ProjectPaths{root},types,max_entries:20_000};let _=tx.send(crate::infrastructure::bundle_feature_discovery::analyze(&repo,&preset,&revision).map(ResultKind::BundleFeatures));});
    }
    fn bf1_ui(&mut self,ui:&mut egui::Ui,ctx:&EditorContext,busy:bool){
        ui.collapsing("Settings / Engine Features — Bundle Discovery (BF1)",|ui|{
            ui.weak("Read-only saved snapshot. Exact source reasons, not compiled sizes or lazy admission. Reanalyze after source/settings edits.");
            if ui.add_enabled(!busy&&self.saved()&&!self.preset.is_empty(),egui::Button::new("Analyze saved bundle features")).clicked(){self.analyze_features(ctx)}
            let Some(r)=&self.bf1 else{return};let v=&r.value;
            if !self.saved()||v["pins"]["presetId"]!=self.preset||v["profile"]["id"]!=self.settings.selected{return}
            ui.label(format!("{} · {} unknown occurrences · {} conflicts",v["status"],v["unknownCount"],v["conflictCount"]));
            ui.weak(format!("Profile {} / preset {} · snapshot {}",v["profile"]["id"],v["pins"]["presetId"],v["fingerprint"]));
            if ui.button("Copy BF1 report JSON").clicked(){ui.ctx().copy_text(v.to_string())}
            let scopes=std::iter::once(&v["startup"]).chain(v["bundles"].as_array().into_iter().flatten()).collect::<Vec<_>>();
            if !scopes.iter().any(|x|x["id"]==self.bf1_scope){self.bf1_scope="startup".into()}
            if ui.button("Show selected logical group").clicked(){if scopes.iter().any(|x|x["id"]==self.group){self.bf1_scope=self.group.clone()}}
            egui::ComboBox::from_id_salt("bf1-scope").selected_text(&self.bf1_scope).show_ui(ui,|ui|{for g in &scopes{if let Some(id)=g["id"].as_str(){ui.selectable_value(&mut self.bf1_scope,id.into(),id);}}});
            ui.add(egui::TextEdit::singleline(&mut self.bf1_filter).hint_text("Filter logical/compiler feature"));
            let q=self.bf1_filter.to_lowercase();
            if let Some(g)=scopes.into_iter().find(|x|x["id"]==self.bf1_scope){
                ui.label(format!("{} reachable source files · {} · archive {}",g["reachableFiles"],g["status"],g["archiveId"]));
                for f in g["features"].as_array().into_iter().flatten(){let id=f["id"].as_str().unwrap_or("?");if !id.contains(&q){continue}
                    ui.collapsing(format!("{} · {} · {}",id,if f["direct"]==true{"Direct"}else{"Transitive"},f["status"].as_str().unwrap_or("?")),|ui|{
                       for w in f["reasonSamples"].as_array().into_iter().flatten(){ui.label(format!("{} / {} · {}",w["source"],w["location"],w["featurePath"]));ui.weak(format!("{} · {}",w["kind"],w["sourceTrace"]));}
                    });
                }
                ui.collapsing("Compiler demand — observed / conservative",|ui|{for f in g["compilerDemand"].as_array().into_iter().flatten(){let id=f["id"].as_str().unwrap_or("?");if id.contains(&q){ui.label(format!("{} · {} · observed {} / conservative {}",id,f["status"],f["observedCount"],f["conservativeCount"]));for w in f["reasonSamples"].as_array().into_iter().flatten(){ui.weak(format!("{} · {} · {}",w["subject"],w["source"],w["reason"]));}}}});
                for (key,color) in [("unknown",egui::Color32::YELLOW),("conflicts",egui::Color32::LIGHT_RED)]{for issue in g[key].as_array().into_iter().flatten(){ui.colored_label(color,format!("{} · {} · {}",issue["code"],issue["source"],issue["detail"]));}}
            }
            ui.collapsing("Installed preserve / shared feature demand",|ui|{ui.label(format!("Installed union: {}",v["installedRequired"]));ui.weak(format!("Outside selected / preserve: {} / {}",v["outsideSelectedUnion"],v["unscopedPreserve"]));for f in v["unscopedCompilerDemand"].as_array().into_iter().flatten(){ui.weak(format!("{} · {} · {}",f["feature"],f["units"],f["reason"]));}for f in v["compilerDemand"].as_array().into_iter().flatten(){ui.label(format!("{} · startup {} · {}",f["id"],f["startup"],f["requestedBy"]));}ui.label(format!("Shared sources: {}",v["sharedSourceCount"]));for f in v["sharedSources"].as_array().into_iter().flatten(){ui.weak(format!("{} · {}",f["source"],f["requestedBy"]));}});
            for key in ["globalUnknown","globalConflicts"]{for issue in v[key].as_array().into_iter().flatten(){ui.colored_label(egui::Color32::YELLOW,format!("{} · {} · {}",issue["code"],issue["source"],issue["detail"]));}}
        });
    }
    fn plan_split(&mut self,ctx:&EditorContext){
        let Some(root)=self.root.clone()else{return};let Some(revision)=self.loaded.as_ref().and_then(BundleDocument::revision)else{return};let types=ctx.asset_types.clone();let preset=self.preset.clone();
        let (tx,rx)=mpsc::channel();self.worker=Some(rx);self.bf2=None;self.bf3=None;
        std::thread::spawn(move||{let repo=FsAssetRepository{paths:ProjectPaths{root},types,max_entries:20_000};let _=tx.send(crate::infrastructure::bundle_feature_discovery::plan_split(&repo,&preset,&revision).map(ResultKind::BundleSplit));});
    }
    fn bf2_ui(&mut self,ui:&mut egui::Ui,ctx:&EditorContext,busy:bool){
        ui.collapsing("Settings / Engine Features — Split Plan & ABI (BF2)",|ui|{
            ui.weak("Preview only: Full Engine (managed baseline), Project Clipped, Bundle Lazy opt-in preview. No compiled executable bytes, no build policy or runtime activation.");
            if ui.add_enabled(!busy&&self.saved()&&!self.preset.is_empty(),egui::Button::new("Plan split from saved inputs")).clicked(){self.plan_split(ctx)}
            ui.add_enabled(false,egui::Button::new("Enable Bundle Lazy")).on_disabled_hover_text("Only works on HTML/Web once BF3/BF4 qualify actual compiled modules and initialization. BF6 owns saved policy.");
            let Some(r)=&self.bf2 else{return};let v=&r.value;
            if !self.saved()||v["pins"]["presetId"]!=self.preset||v["profile"]["id"]!=self.settings.selected{return}
            ui.label(format!("{} · {} Unknown · {} conflicts",v["status"],v["unknownCount"],v["conflictCount"]));
            ui.weak(format!("Registry source ABI: {} · report {}",v["registry"]["sha256"],v["fingerprint"]));
            if ui.button("Copy BF2 plan JSON").clicked(){ui.ctx().copy_text(v.to_string())}
            let modes=v["modes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            egui::Grid::new("bf2-comparison").striped(true).show(ui,|ui|{
                ui.strong("Mode");ui.strong("Startup source B");ui.strong("Total source B");ui.strong("Chunks");ui.end_row();
                for m in modes{ui.label(m["mode"].as_str().unwrap_or("?"));ui.label(m["sizes"]["startupSourceBytes"].to_string());ui.label(m["sizes"]["totalSourceBytes"].to_string());ui.label(m["chunks"].as_array().map_or(0,Vec::len).to_string());ui.end_row();}
            });
            ui.weak("Source bytes: exact unique LF-normalized Engine source bytes. Compiled startup/total size unknown until BF3.");
            if self.bf2_mode.is_empty(){self.bf2_mode="bundle-lazy".into()}
            egui::ComboBox::from_id_salt("bf2-mode").selected_text(&self.bf2_mode).show_ui(ui,|ui|{for id in ["full-engine","project-clipped","bundle-lazy"]{ui.selectable_value(&mut self.bf2_mode,id.into(),id);}});
            ui.add(egui::TextEdit::singleline(&mut self.bf2_filter).hint_text("Filter chunk, feature or bundle"));
            let query=self.bf2_filter.to_lowercase();
            let Some(m)=modes.iter().find(|m|m["mode"]==self.bf2_mode)else{return};
            ui.label(format!("{} · Source ABI {}",m["status"],m["abi"]["sourceAbiSha256"]));
            for issue in m["blockers"].as_array().into_iter().flatten(){ui.colored_label(egui::Color32::YELLOW,issue.as_str().unwrap_or("?"));}
            ui.collapsing("Initialization order / dependency DAG",|ui|{
                ui.label(m["initializationOrder"].to_string());
                for c in m["chunks"].as_array().into_iter().flatten(){let id=c["id"].as_str().unwrap_or("?");if !id.contains(&query)&&!c["features"].to_string().contains(&query){continue}
                    ui.collapsing(format!("{id} · {} · {} source B",c["placement"],c["sourceBytes"]),|ui|{ui.label(format!("Features: {} · depends: {}",c["features"],c["dependencies"]));ui.weak(format!("Source plan path: {}",c["path"]));ui.weak(format!("Source plan SHA: {}",c["sourcePlanSha256"]));ui.weak(format!("Boundaries: {}",c["boundaryCounts"]));for src in c["sources"].as_array().into_iter().flatten().take(12){ui.small(format!("{} · {} B",src["path"],src["bytes"]));}});
                }
            });
            ui.collapsing("Feature ownership / bundle routes",|ui|{
                for f in m["featureOwners"].as_array().into_iter().flatten(){if f["id"].as_str().unwrap_or("").contains(&query){ui.label(format!("{} → {} · {}",f["id"],f["chunkId"],f["reason"]));}}
                for b in m["bundles"].as_array().into_iter().flatten(){if b["id"].as_str().unwrap_or("").contains(&query){ui.label(format!("{} · {} · {} source B",b["id"],b["chunks"],b["sourceBytes"]));}}
            });
        });
    }
    fn compile_bf3(&mut self,ctx:&EditorContext){
        let Some(root)=self.root.clone()else{return};let Some(revision)=self.loaded.as_ref().and_then(BundleDocument::revision)else{return};let types=ctx.asset_types.clone();let preset=self.preset.clone();let compare=self.bf3_compare.unwrap_or(true);
        let (tx,rx)=mpsc::channel();self.worker=Some(rx);
        std::thread::spawn(move||{let repo=FsAssetRepository{paths:ProjectPaths{root},types,max_entries:20_000};let _=tx.send(crate::infrastructure::bundle_feature_discovery::compile_split(&repo,&preset,&revision,compare).map(|(p,r)|ResultKind::BundleCompiled(p,r)));});
    }
    fn bf3_ui(&mut self,ui:&mut egui::Ui,ctx:&mut EditorContext,busy:bool){
        ui.collapsing("Settings / Engine Features — Compiled WebGL2 split (BF3)",|ui|{
            ui.weak("Actual pinned ccbuild static ESM engine package; separate from Build Player. Writes a new build/bf3 directory. BF4 owns runtime feature admission; no native target or executable activation.");
            let mut compare=self.bf3_compare.unwrap_or(true);if ui.checkbox(&mut compare,"Compile Full Engine / Project Clipped baselines too").changed(){self.bf3_compare=Some(compare);}
            if ui.add_enabled(!busy&&!ctx.build_busy()&&self.saved()&&!self.preset.is_empty(),egui::Button::new("Compile saved split (detached BF3)")).clicked(){self.compile_bf3(ctx)}
            let Some((path,r))=&self.bf3 else{return};let v=&r.value;
            if !self.saved()||v["pins"]["presetId"]!=self.preset||v["profile"]["id"]!=self.settings.selected{return}
            ui.label(format!("{} · actual executable files {}",v["status"],v["executableFiles"].as_array().map_or(0,Vec::len)));
            ui.weak(format!("Compiled source ABI: {}",v["abi"]["compiledAbiSha256"]));
            ui.horizontal(|ui|{if ui.button("Open compiled engine package").clicked(){ctx.open_path(path)}if ui.button("Copy BF3 verified manifest").clicked(){ui.ctx().copy_text(v.to_string())}});
            ui.label(format!("Output: {}",path.display()));
            egui::Grid::new("bf3-measured").striped(true).show(ui,|ui|{
                ui.strong("Scope");ui.strong("Raw B");ui.strong("gzip B");ui.strong("Brotli B");ui.end_row();
                for key in ["startup","startupPotential","total","deferred"]{let s=&v["measurements"][key];ui.label(key);ui.label(s["bytes"].to_string());ui.label(s["gzipBytes"].to_string());ui.label(s["brotliBytes"].to_string());ui.end_row();}
                for s in v["measurements"]["baseline"].as_array().into_iter().flatten(){ui.label(s["mode"].as_str().unwrap_or("?"));ui.label(s["bytes"].to_string());ui.label(s["gzipBytes"].to_string());ui.label(s["brotliBytes"].to_string());ui.end_row();}
            });
            ui.collapsing("Real ESM entry / hash / bundle routes",|ui|{
                for c in v["chunks"].as_array().into_iter().flatten(){ui.label(format!("{} · {} · {} new bytes",c["id"],c["entry"],c["actualNewBytes"]));ui.weak(format!("Features {} · actual files {}",c["features"],c["files"]));}
                for b in v["bundles"].as_array().into_iter().flatten(){ui.label(format!("{} · {}",b["id"],b["entries"]));}
                for f in v["executableFiles"].as_array().into_iter().flatten(){ui.small(format!("{} · {} B · {}",f["path"],f["bytes"],f["sha256"]));}
            });
            ui.weak("Strict source-derived declaration probes validated. No installed runtime ABI or lazy loader yet.");
        });
    }
    fn bf4_ui(&mut self,ui:&mut egui::Ui,ctx:&mut EditorContext,busy:bool){
        ui.collapsing("Settings / Engine Features — Runtime admission (BF4)",|ui|{
            ui.weak("Prepare verified installed ESM loader package from an exact BF3 output. No arbitrary JS/CDN fallback. Real runtime fixture qualification is separate; normal Build Player and BF5 AssetManager integration remain unchanged.");
            if ui.add_enabled(self.bf3.is_some()&&!busy,egui::Button::new("Use latest compiled BF3 package")).clicked(){if let Some((path,r))=&self.bf3{self.bf4_source=path.display().to_string();self.bf4_pin=r.value["fingerprint"].as_str().unwrap_or("").to_owned();}}
            ui.add(egui::TextEdit::singleline(&mut self.bf4_source).hint_text("Absolute BF3 engine package directory"));
            ui.add(egui::TextEdit::singleline(&mut self.bf4_pin).hint_text("Verified BF3 manifest SHA-256"));
            let ready=!busy&&!ctx.build_busy()&&PathBuf::from(&self.bf4_source).is_absolute()&&self.bf4_pin.len()==64&&self.root.is_some();
            if ui.add_enabled(ready,egui::Button::new("Seal installed admission package")).clicked(){let root=self.root.clone().unwrap();let source=PathBuf::from(&self.bf4_source);let pin=self.bf4_pin.clone();let(tx,rx)=mpsc::channel();self.worker=Some(rx);
                std::thread::spawn(move||{let _=tx.send(crate::infrastructure::bundle_feature_discovery::seal_bf4(&root,&source,&pin).map(|(p,r)|ResultKind::BundleAdmission(p,r)));});
            }
            if let Some((path,r))=&self.bf4{let v=&r.value;ui.label(format!("{} · runtimeQualified {}",v["status"],v["runtimeQualified"]));ui.weak(format!("Admission SHA: {}",v["admissionSha256"]));ui.weak(format!("Compiled ABI: {}",v["compiledAbiSha256"]));ui.label(path.display().to_string());ui.horizontal(|ui|{if ui.button("Open installed admission package").clicked(){ctx.open_path(path)}if ui.button("Copy verified BF4 receipt").clicked(){ui.ctx().copy_text(v.to_string())}});}
            ui.add_enabled(false,egui::Button::new("Use lazy features in Build Player")).on_disabled_hover_text("BF5 integrates AssetManager/Addressables; BF6 owns saved policy. Only HTML/WebGL2 qualified; native and WebGPU unsupported.");
        });
    }
    fn bf5_ui(&mut self,ui:&mut egui::Ui,ctx:&mut EditorContext,busy:bool){
        ui.collapsing("Settings / Engine Features — Addressables native admission (BF5)",|ui|{
            ui.weak("Bind exact BF4 installed Engine and independently pinned AB2 content. Runtime features activate before native AssetManager deserialization; leases release references, not JS modules.");
            if ui.add_enabled(self.bf4.is_some()&&!busy,egui::Button::new("Use latest sealed BF4 package")).clicked(){if let Some((p,r))=&self.bf4{self.bf5_source=p.display().to_string();self.bf5_pin=r.value["fingerprint"].as_str().unwrap_or("").into();}}
            ui.add(egui::TextEdit::singleline(&mut self.bf5_source).hint_text("Absolute BF4 package directory"));
            ui.add(egui::TextEdit::singleline(&mut self.bf5_pin).hint_text("BF4 receipt fingerprint"));
            ui.add(egui::TextEdit::singleline(&mut self.bf5_archive).hint_text("Absolute AB2 content directory"));
            ui.add(egui::TextEdit::singleline(&mut self.bf5_archive_pin).hint_text("AB2 receipt SHA-256"));
            let ready=!busy&&!ctx.build_busy()&&self.root.is_some()&&PathBuf::from(&self.bf5_source).is_absolute()&&PathBuf::from(&self.bf5_archive).is_absolute()&&self.bf5_pin.len()==64&&self.bf5_archive_pin.len()==64;
            if ui.add_enabled(ready,egui::Button::new("Seal native Addressables feature binding")).clicked(){
                let root=self.root.clone().unwrap();let source=PathBuf::from(&self.bf5_source);let pin=self.bf5_pin.clone();let archive=PathBuf::from(&self.bf5_archive);let archive_pin=self.bf5_archive_pin.clone();let(tx,rx)=mpsc::channel();self.worker=Some(rx);
                std::thread::spawn(move||{let _=tx.send(crate::infrastructure::bundle_feature_discovery::seal_bf5(&root,&source,&pin,&archive,&archive_pin).map(|(p,r)|ResultKind::BundleBinding(p,r)));});
            }
            if let Some((path,r))=&self.bf5{let v=&r.value;ui.label(format!("{} bundle routes · {} native assets",v["bundles"],v["assets"]));ui.weak(format!("Binding SHA: {}",v["bindingSha256"]));ui.label(path.display().to_string());ui.horizontal(|ui|{if ui.button("Open BF5 binding").clicked(){ctx.open_path(path)}if ui.button("Copy verified BF5 receipt").clicked(){ui.ctx().copy_text(v.to_string())}});}
            ui.add_enabled(false,egui::Button::new("Use BF5 in normal Build Player")).on_disabled_hover_text("Only HTML/WebGL2. Native targets unsupported. Configure saved policy in the BF6 section below.");
        });
    }
    fn bf8_ui(&mut self,ui:&mut egui::Ui,busy:bool){
        ui.collapsing("Settings / Engine Features — Qualification & Budgets (BF8)",|ui|{
            ui.weak("Compare the same pinned FC3 Release source, packed Project Clipped control and Bundle Lazy output. Cold Chromium, actual WebGL2 frame, identity payload bytes, late loads, repeat leases. A passing detached local candidate is not device or production certification.");
            ui.add_enabled_ui(!busy,|ui|{
                for (i,label) in ["FC3 source folder","FC3 export receipt SHA-256","Project Clipped player folder","Project Clipped AB5 report SHA-256","Bundle Lazy player folder","Bundle Lazy AB5 report SHA-256"].iter().enumerate(){ui.label(*label);ui.add(egui::TextEdit::singleline(&mut self.bf8_form.inputs[i]).desired_width(f32::INFINITY));}
                if let Some(last)=self.last.as_ref().filter(|o|o.player()){
                    let baseline=last.report["bf6"]["baseline"].as_str();
                    if matches!(baseline,Some("project-clipped"|"bundle-lazy"))&&ui.button("Use selected pinned output").clicked(){let i=if baseline==Some("project-clipped"){2}else{4};self.bf8_form.inputs[i]=last.root.to_string_lossy().into_owned();self.bf8_form.inputs[i+1]=last.report_sha256.clone();}
                }
                ui.label("Maxima (JSON; omitted = no cap). Identity bytes, elapsed ms, renderer JS heap; unavailable capped measurements fail.");
                ui.add(egui::TextEdit::multiline(&mut self.bf8_form.caps).desired_rows(5).desired_width(f32::INFINITY));
                ui.label("Caps: bootRequests, bootBytes, bootEngineRequests, bootEngineBytes, bootArchiveRequests, bootArchiveBytes; late equivalents; repeatRequests, repeatBytes, firstPlayableMs, lateLoadMs, repeatLoadMs, jsHeapBytes, installedBytes, bootEngineRegressionBytes, bootRegressionBytes, firstPlayableRegressionMs.");
                ui.horizontal(|ui|{ui.label("Cold runs per mode");ui.add(egui::DragValue::new(&mut self.bf8_form.samples).range(1..=5));});
                if ui.button("Run BF8 qualification (local)").clicked(){
                    let caps=serde_json::from_str::<serde_json::Value>(&self.bf8_form.caps).map_err(|e|e.to_string()).and_then(|v|{crate::domain::bundle_feature_stripping::qualification::budget(&v)?;Ok(v)});
                    match (self.root.clone(),caps){(Some(root),Ok(caps))=>{let inputs=self.bf8_form.inputs.clone();let samples=self.bf8_form.samples;let(tx,rx)=mpsc::channel();self.worker=Some(rx);self.bf8=None;std::thread::spawn(move||{let _=tx.send(crate::infrastructure::bundle_feature_discovery::qualify_bf8(&root,inputs,caps,samples).map(|(p,r)|ResultKind::BundleQualification(p,r)));});},(_,Err(e))=>self.message=e,_=>self.message="No saved project".into()}
                }
            });
            if let Some((path,r))=&self.bf8{ui.colored_label(if r.passed{egui::Color32::LIGHT_GREEN}else{egui::Color32::LIGHT_RED},if r.passed{"Local qualified candidate"}else{"Budget blocked — no candidate"});ui.weak(path.display().to_string());ui.label(format!("Browser: {} · {} samples",r.value["browser"],r.value["sampleCount"]));
                if let Ok(rows)=r.comparison(){egui::ScrollArea::horizontal().id_salt("bf8-comparison-scroll").show(ui,|ui|{egui::Grid::new("bf8-comparison").striped(true).show(ui,|ui|{for h in ["Worst sampled metric","FC3 loose","Project Clipped","Bundle Lazy"]{ui.strong(h);}ui.end_row();for (label,cells) in rows{ui.label(label);for v in cells{ui.label(if v.is_null(){"N/A".into()}else{v.to_string()});}ui.end_row();}});});}
                ui.collapsing("Budget metrics (Bundle Lazy)",|ui|{
                if let Some(metrics)=r.value["metrics"].as_object(){egui::Grid::new("bf8-metrics").striped(true).show(ui,|ui|{for (k,v) in metrics{ui.label(k);ui.label(if v.is_null(){"Unavailable".into()}else{v.to_string()});ui.end_row();}});}
                });
                for issue in r.value["result"]["violations"].as_array().into_iter().flatten(){ui.colored_label(egui::Color32::LIGHT_RED,format!("{}: {} > {}",issue["metric"],issue["actual"],issue["max"]));}
                ui.weak("GPU bytes unavailable; native, WebGPU and other device targets not qualified.");
                if ui.button("Copy BF8 report JSON").clicked(){ui.ctx().copy_text(r.value.to_string());}if ui.button("Copy report fingerprint").clicked(){ui.ctx().copy_text(r.value["fingerprint"].as_str().unwrap_or("").to_owned());}
            }
        });
    }
    fn bf6_ui(&mut self,ui:&mut egui::Ui,busy:bool){
        use crate::domain::content_addressables::planner::{EngineBaseline,EngineFeatureMode,EngineFeatures,BF6_MUTABLE_FEATURES};
        let Some(profile)=self.profile()else{return};let mut draft=profile.engine_features.clone();let original=draft.clone();
        ui.collapsing("Settings / Engine Features — Saved stripping policy (BF6)",|ui|{
            ui.weak("One policy per Addressables profile. Save or Discard with the rest of Addressables settings; Analyze and Build read the exact saved revision. Only HTML/WebGL2.");
            let mut enabled=draft.is_some();if ui.add_enabled(!busy,egui::Checkbox::new(&mut enabled,"Use BF6 Engine Features in Build Player")).changed(){draft=enabled.then(EngineFeatures::default);}
            let Some(policy)=draft.as_mut()else{ui.weak("Legacy Project Clipped (AB8). No implicit Bundle Lazy.");return};
            ui.add_enabled_ui(!busy,|ui|{
                egui::ComboBox::from_id_salt("bf6-baseline").selected_text(format!("{:?}",policy.baseline)).show_ui(ui,|ui|{
                    ui.selectable_value(&mut policy.baseline,EngineBaseline::FullEngine,"Full Engine (managed WebGL2)");
                    ui.selectable_value(&mut policy.baseline,EngineBaseline::ProjectClipped,"Project Clipped");
                    ui.selectable_value(&mut policy.baseline,EngineBaseline::BundleLazy,"Bundle Lazy");
                });
                let groups=self.groups();if !self.bf6_scope.is_empty()&&!groups.contains(&self.bf6_scope){self.bf6_scope.clear();}
                egui::ComboBox::from_id_salt("bf6-override-scope").selected_text(if self.bf6_scope.is_empty(){"Profile baseline"}else{&self.bf6_scope}).show_ui(ui,|ui|{ui.selectable_value(&mut self.bf6_scope,String::new(),"Profile baseline");for g in groups{ui.selectable_value(&mut self.bf6_scope,g.clone(),g);}});
                ui.add(egui::TextEdit::singleline(&mut self.bf6_filter).hint_text("Filter compiler feature"));
                let scope=(!self.bf6_scope.is_empty()).then_some(self.bf6_scope.as_str());
                match crate::domain::bundle_feature_stripping::embedded(){Ok(inventory)=>{
                    egui::ScrollArea::vertical().id_salt("bf6-feature-tree").max_height(325.).show(ui,|ui|{
                        for f in inventory.compiler.iter().filter(|f|f.id.contains(&self.bf6_filter.to_lowercase())){
                            let mutable=BF6_MUTABLE_FEATURES.contains(&f.id.as_str());
                            ui.horizontal(|ui|{
                                let size=self.bf2.as_ref().and_then(|report|report.value["modes"].as_array()).and_then(|modes|modes.iter().find(|m|m["mode"]=="bundle-lazy")).and_then(|m|{let owner=m["featureOwners"].as_array()?.iter().find(|r|r["id"]==f.id)?["chunkId"].as_str()?;let chunk=m["chunks"].as_array()?.iter().find(|c|c["id"]==owner)?;Some(format!("Chunk {owner}: {} source bytes, shared (not per-feature).",chunk["sourceBytes"]))}).unwrap_or_else(||"Analyze saved policy for source size; compiled bytes measured after build.".into());
                                ui.label(&f.id).on_hover_text(format!("{}
Units: {}
Dependencies: {}
{}",f.reason,f.units.join(", "),f.dependent_modules.join(", "),size));
                                if !mutable{ui.add_enabled(false,egui::Button::new(f.status.label())).on_disabled_hover_text(format!("Only works on HTML/WebGL2. {}",f.status.disabled_reason()));return}
                                let mut chosen=policy.explicit(scope,&f.id);let old=chosen;
                                let label=chosen.map(|m|m.label().to_owned()).unwrap_or_else(||if scope.is_some(){format!("Inherit ({})",policy.effective(scope,&f.id).unwrap_or_default().label())}else{"Auto".into()});
                                egui::ComboBox::from_id_salt(("bf6-mode",scope.unwrap_or("profile"),&f.id)).selected_text(label).show_ui(ui,|ui|{
                                    ui.selectable_value(&mut chosen,None,if scope.is_some(){"Inherit"}else{"Default Auto"});for m in [EngineFeatureMode::Auto,EngineFeatureMode::Include,EngineFeatureMode::Strip,EngineFeatureMode::ForceBoot]{ui.selectable_value(&mut chosen,Some(m),m.label());}
                                });if old!=chosen{policy.set(scope,&f.id,chosen);}
                            });
                        }
                    });
                },Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,e);}}
            });
            if let Some(r)=&self.bf2{let p=&r.value["bf6"];if !p.is_null(){ui.label(format!("Saved policy: {}",p["status"]));for c in p["conflicts"].as_array().into_iter().flatten(){ui.colored_label(egui::Color32::LIGHT_RED,format!("{} / {}: {}",c["scope"],c["feature"],c["reason"]));}if let Some(m)=r.value["modes"].as_array().and_then(|ms|ms.iter().find(|m|m["mode"]=="bundle-lazy")){ui.weak(format!("Source bytes: startup {} / total {} (not compiled size)",m["sizes"]["startupSourceBytes"],m["sizes"]["totalSourceBytes"]));}}}
        });
        if draft!=original{if let Some(p)=self.profile_mut(){p.engine_features=draft;}self.changed();}
    }
    fn inspect(&mut self,kind:&'static str){
        let Some(root)=self.root.clone()else{return};let preset=self.preset.clone();let profile=self.settings.selected.clone();let (tx,rx)=mpsc::channel();self.worker=Some(rx);
        std::thread::spawn(move||{let _=tx.send(crate::infrastructure::build::inspect_addressable_output(&root,&preset,&profile,kind).map(ResultKind::Output));});
    }
    fn queue(&mut self,ctx:&mut EditorContext,action:Action){
        let Some(a)=self.analysis.as_ref()else{return};let pin=if action==Action::UpdatePrevious{self.previous.as_ref().map(|p|p.report_sha256.clone())}else{None};
        let intent=Intent{action,saved_revision:a.revision.clone(),request:a.request.clone(),previous_pin:pin};
        match ctx.queue_addressable_export(&self.preset,intent){Ok(())=>self.message=format!("AB5 {} queued on actual GD15/FC4 worker.",action.cli()),Err(e)=>self.message=e}
    }
    fn poll(&mut self,ui:&egui::Ui,ctx:&EditorContext){
        if let Some(w)=&self.worker{match w.try_recv(){
            Ok(result)=>{self.worker=None;match result{
                Ok(ResultKind::Analysis(a))=>{if self.saved()&&self.loaded.as_ref().and_then(BundleDocument::revision).as_deref()==Some(&a.revision)&&a.request.config==self.settings{self.generated_groups=a.plan["catalog"]["bundles"].as_array().into_iter().flatten().filter_map(|b|b["id"].as_str()).filter(|b|b.starts_with("ab-shared-")).map(str::to_owned).collect();let blocked=a.bf6.as_ref().is_some_and(|r|r.value["status"]!="split-source-advisory");if let Some(r)=&a.bf6{if r.value["pins"]["presetId"]!=self.preset{self.message="BF6 preset changed; Analyze again.".into();return}self.bf2=Some(r.clone());}self.analysis=Some(a);self.message=if blocked{"BF6 saved policy has conflicts; Build blocked.".into()}else{"Saved layout and Engine Features checked; actual byte counts measured on build.".into()}}},
                Ok(ResultKind::BundleFeatures(r))=>{if self.saved()&&self.loaded.as_ref().and_then(BundleDocument::revision).as_deref()==r.value["pins"]["savedRevision"].as_str()&&r.value["pins"]["presetId"]==self.preset&&r.value["profile"]["id"]==self.settings.selected{self.bf1=Some(r);self.message="BF1 saved bundle feature audit complete (advisory only).".into();}},
                Ok(ResultKind::BundleSplit(r))=>{if self.saved()&&self.loaded.as_ref().and_then(BundleDocument::revision).as_deref()==r.value["pins"]["savedRevision"].as_str()&&r.value["pins"]["presetId"]==self.preset&&r.value["profile"]["id"]==self.settings.selected{self.bf2=Some(r);self.message="BF2 source split plan checked (no executable admission).".into();}},
                Ok(ResultKind::BundleCompiled(path,r))=>{if self.saved()&&self.loaded.as_ref().and_then(BundleDocument::revision).as_deref()==r.value["pins"]["savedRevision"].as_str()&&r.value["pins"]["presetId"]==self.preset&&r.value["profile"]["id"]==self.settings.selected{self.bf3=Some((path,r));self.message="BF3 actual ESM engine files verified; runtime admission remains disabled.".into();}},
                Ok(ResultKind::BundleAdmission(path,r))=>{self.bf4=Some((path,r));self.message="BF4 installed executable admission package sealed; local runtime fixture qualification separate.".into();},
                Ok(ResultKind::BundleBinding(path,r))=>{self.bf5=Some((path,r));self.message="BF5 binding sealed; normal build policy remains unchanged.".into();},
                Ok(ResultKind::BundleQualification(path,r))=>{self.message=if r.passed{"BF8 local qualification passed; exact candidate copied."}else{"BF8 budget blocked; report retained, no candidate."}.into();self.bf8=Some((path,r));},
                Ok(ResultKind::Output(out))=>{if out.report["presetId"]==self.preset&&out.report["profileId"]==self.settings.selected{if out.player(){self.previous=Some(out.clone())}self.last=Some(out);self.message="Existing output verified. Local unsigned report pin selected.".into()}},
                Ok(ResultKind::Retained(out))=>{self.retained=Some(out);self.message="AB6 version retained and reverified. Use its pin as base or previous.".into();},
                Ok(ResultKind::Migration(out,r))=>{self.migration=Some((out,r));self.message="AB8 migration verified into a new directory; legacy unchanged.".into();},
                Ok(ResultKind::Production(path,r))=>{self.production=Some((path,r));self.message="AB7 local production package sealed and reverified.".into();},
                Ok(ResultKind::Signed(path,r))=>{self.signed=Some((path,r));self.message="AB6 signed data-only update exported locally. Trust policy must be provisioned separately.".into();},
                Err(e)=>self.message=e
            }},
            Err(mpsc::TryRecvError::Disconnected)=>{self.worker=None;self.message="AB5 worker ended without evidence".into()},
            Err(mpsc::TryRecvError::Empty)=>ui.ctx().request_repaint_after(Duration::from_millis(120)),
        }}
        if let Some(out)=ctx.export_history.iter().filter_map(|r|r.archive.as_ref()).find(|r|r.report["presetId"]==self.preset&&r.report["profileId"]==self.settings.selected){
            if self.observed_build_pin.as_deref()!=Some(&out.report_sha256){self.observed_build_pin=Some(out.report_sha256.clone());self.last=Some(out.clone());if out.player(){self.previous=Some(out.clone());}self.message="AB5 verified local output published.".into();}
        }
    }
    fn updates(&mut self,ui:&mut egui::Ui,ctx:&mut EditorContext,busy:bool){
        ui.collapsing("AB6 / BF7 · Signed content updates (local)",|ui|{
            ui.weak("Retain the exact installed and previous version before rebuilding. BF7 requires a rebuilt BF6 player with installed witness; signed updates can only require authorized shipped features. New/missing Engine feature, ABI, native/runtime changes require NEW_APP_REQUIRED. Legacy AB6 remains data-only. No deployment.");
            if let Some(last)=self.last.clone(){
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(!busy,egui::Button::new("Retain selected output")).clicked(){if let Some(root)=self.root.clone(){let (tx,rx)=mpsc::channel();self.worker=Some(rx);let retained_last=last.clone();std::thread::spawn(move||{let _=tx.send(crate::infrastructure::build::retain_addressable_version(&root,&retained_last).map(ResultKind::Retained));});}}
                });
                if ui.button("Use last build as candidate").clicked(){self.update.candidate=last.root.to_string_lossy().into_owned();self.update.candidate_pin=last.report_sha256;}
            }
            if let Some(r)=&self.retained{ui.label(format!("Retained g{} · {}",r.report["generation"],r.root.display()));
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(r.player()&&(r.report["bf6"].is_null()||r.report["bf6"]["bf7WitnessSha256"].is_string())&&r.report["qualification"]["source"]["web"]["persistData"]!=false,egui::Button::new("Use retained as installed base")).on_disabled_hover_text("BF7: rebuild BF6 Player with installed ABI witness and persistent Web database.").clicked(){self.update.base=r.root.to_string_lossy().into_owned();self.update.base_pin=r.report_sha256.clone();}
                    if ui.button("Use retained as previous").clicked(){self.update.previous=r.root.to_string_lossy().into_owned();self.update.previous_pin=r.report_sha256.clone();}
                });
            }
            ui.add_enabled_ui(!busy,|ui|{
                ui.checkbox(&mut self.update.ab2_candidates,"Previous & candidate are AB2 content roots (use AB2 receipt pins)");
                for (label,path,pin) in [("Installed base (AB5 player)",&mut self.update.base,&mut self.update.base_pin),("Previous generation",&mut self.update.previous,&mut self.update.previous_pin),("Candidate build",&mut self.update.candidate,&mut self.update.candidate_pin)]{
                    ui.label(label);ui.add(egui::TextEdit::singleline(path).hint_text("Absolute verified output directory").desired_width(f32::INFINITY));ui.add(egui::TextEdit::singleline(pin).hint_text("Exact AB5 report / AB2 receipt SHA-256").desired_width(f32::INFINITY));
                }
                ui.label("Signing request JSON: publisher, channel, sequence, changes [{id,path,sha256}]");ui.text_edit_singleline(&mut self.update.request);
                ui.label("Local Ed25519 PEM signing key path (never saved to project)");ui.text_edit_singleline(&mut self.update.key);
                ui.horizontal(|ui|{ui.label("New signed output name");ui.text_edit_singleline(&mut self.update.output);});
                let ready=crate::application::export_presets::slug(&self.update.output)&&[&self.update.base_pin,&self.update.previous_pin,&self.update.candidate_pin].iter().all(|x|x.len()==64)&&[&self.update.base,&self.update.previous,&self.update.candidate,&self.update.request,&self.update.key].iter().all(|s|PathBuf::from(s.as_str()).is_absolute());
                if ui.add_enabled(ready,egui::Button::new("Build signed update (local)")).clicked(){if let Some(root)=self.root.clone(){
                    let form=&self.update;let req=crate::infrastructure::build::SignedUpdateRequest{base:PathBuf::from(&form.base),base_pin:form.base_pin.clone(),previous:PathBuf::from(&form.previous),previous_pin:form.previous_pin.clone(),candidate:PathBuf::from(&form.candidate),candidate_pin:form.candidate_pin.clone(),request:PathBuf::from(&form.request),signing_key:PathBuf::from(&form.key),name:form.output.clone(),ab2_candidates:form.ab2_candidates};
                    let (tx,rx)=mpsc::channel();self.worker=Some(rx);std::thread::spawn(move||{let _=tx.send(crate::infrastructure::build::sign_addressable_update(&root,req).map(|(p,r)|ResultKind::Signed(p,r)));});
                }}
            });
            if let Some((path,r))=&self.signed{ui.label(format!("Signed g{} · {} changed archive bytes",r["manifest"]["generation"],r["downloadBytes"]));let a=&r["manifest"]["featureAdmission"];if !a.is_null(){ui.weak(format!("BF7 installed ABI: {}",a["compiledAbiSha256"]));ui.weak(format!("Next binding: {}",a["nextBindingSha256"]));for row in a["required"].as_array().into_iter().flatten(){ui.label(format!("{} · features {} · installed chunks {}",row["bundleId"],row["features"],row["chunks"]));}}ui.horizontal(|ui|{if ui.button("Open signed content").clicked(){ctx.open_path(path)}if ui.button("Copy public trust policy").clicked(){ui.ctx().copy_text(r["trust"].to_string())}});}
        });
    }
    fn group_tree(&mut self,ui:&mut egui::Ui,ctx:&mut EditorContext){
        ui.heading("Groups / Assets");
        let groups=self.groups();let mut choose=None;
        for id in &groups{
            let count=self.report.as_ref().and_then(|r|r.bundles.iter().find(|b|&b.id==id)).map(|b|b.assets).unwrap_or(0);
            let resp=ui.add(egui::Button::new(format!("{id}  ({count})")).selected(self.group==*id).sense(egui::Sense::click_and_drag()));resp.dnd_set_drag_payload(GroupDrag(id.clone()));
            #[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new(("ab5-group",id)),resp.rect));
            if resp.clicked(){choose=Some(id.clone())}
        }
        if let Some(id)=choose{self.set_group(&id)}
        ui.horizontal(|ui|{ui.add(egui::TextEdit::singleline(&mut self.new_group).hint_text("new-group").desired_width(120.));
            let folder=match ctx.selection.current(){Selection::Asset(u)=>ctx.asset(u).filter(|a|a.is_dir&&!a.editor_only&&a.url!="db://assets").cloned(),_=>None};
            if ui.add_enabled(folder.is_some()&&crate::application::export_presets::slug(&self.new_group),egui::Button::new("Add selected folder")).clicked(){
                let f=folder.unwrap();let mut next=self.cfg.clone();next.bundles.push(BundleDefinition{id:self.new_group.clone(),root:RecentAsset{uuid:f.uuid,url:f.url},dependencies:vec![]});
                match next.validate(ctx.assets_repo()){Ok(())=>{self.cfg=next;let id=std::mem::take(&mut self.new_group);self.set_group(&id);self.refresh_report(ctx);self.changed()},Err(e)=>self.message=e}
            }
        });
        if ui.add_enabled(self.group!="main",egui::Button::new("Remove group (keep files)")).clicked(){self.remove_group(ctx)}
        ui.separator();ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Address / UUID / label / path"));
        let query=self.query.to_lowercase();let items=self.report.as_ref().map(|r|r.assets.iter().filter(|a|a.bundle==self.group&&!addressables::is_script(a)).filter(|a|{
            let e=self.settings.entries.iter().find(|e|e.uuid==a.uuid);query.is_empty()||a.url.to_lowercase().contains(&query)||a.uuid.contains(&query)||e.is_some_and(|e|e.address.as_ref().is_some_and(|s|s.to_lowercase().contains(&query))||e.labels.iter().any(|l|l.contains(&query)))
        }).map(|a|(a.uuid.clone(),a.url.clone(),a.kind.clone())).collect::<Vec<_>>()).unwrap_or_default();
        egui::ScrollArea::vertical().id_salt("ab5-assets").max_height(270.).show(ui,|ui|{
            for (id,url,kind) in &items{let entry=self.settings.entries.iter().find(|e|&e.uuid==id);let label=entry.and_then(|e|e.address.as_ref()).map(String::as_str).unwrap_or(url);
                if ui.selectable_label(self.asset==*id,format!("{}  [{}]",label,kind)).clicked(){self.asset=id.clone();self.selected_entry.clear();}
                if entry.is_some(){ui.weak(url);}
            }
        });
    }
    fn inspector(&mut self,ui:&mut egui::Ui,ctx:&mut EditorContext){
        ui.heading("Inspector");ui.strong(format!("Group: {}",self.group));
        if let Some(b)=self.cfg.bundles.iter().find(|b|b.id==self.group){ui.weak(&b.root.url);}
        let ids=self.groups();
        let deps=if self.group=="main"{Some(&mut self.cfg.main_dependencies)}else{self.cfg.bundles.iter_mut().find(|b|b.id==self.group).map(|b|&mut b.dependencies)};
        let mut changed=false;
        if let Some(deps)=deps{ui.label("Declared dependencies");ui.horizontal_wrapped(|ui|{for id in ids.iter().filter(|id|**id!=self.group){let mut on=deps.contains(id);if ui.checkbox(&mut on,id).changed(){if on{deps.push(id.clone());deps.sort()}else{deps.retain(|v|v!=id)}changed=true}}});}
        if changed{self.refresh_report(ctx);self.changed();}
        if self.selected_collector!=self.group{
            self.selected_collector=self.group.clone();let c=self.settings.collectors.iter().find(|c|c.bundle_id==self.group);
            self.collector_kinds=c.map(|c|c.kinds.join(", ")).unwrap_or_default();self.collector_labels=c.map(|c|c.labels.join(", ")).unwrap_or_default();self.collector_rule=Some(c.map(|c|c.address_rule).unwrap_or(AddressRule::RelativePath));
        }
        ui.collapsing("Collector rules",|ui|{
            ui.label("Kinds (comma-separated; empty = all)");ui.text_edit_singleline(&mut self.collector_kinds);ui.label("Labels");ui.text_edit_singleline(&mut self.collector_labels);
            let mut rule=self.collector_rule.unwrap_or(AddressRule::RelativePath);
            ui.horizontal_wrapped(|ui|{for (v,name) in [(AddressRule::RelativePath,"Relative"),(AddressRule::Uuid,"UUID"),(AddressRule::None,"No address")]{ui.radio_value(&mut rule,v,name);}});
            self.collector_rule=Some(rule);
            ui.horizontal(|ui|{
                if ui.button("Apply collector").clicked(){self.settings.collectors.retain(|c|c.bundle_id!=self.group);self.settings.collectors.push(Collector{bundle_id:self.group.clone(),kinds:Self::parse_list(&self.collector_kinds),address_rule:rule,labels:Self::parse_list(&self.collector_labels)});self.changed()}
                if ui.button("Remove collector").clicked(){self.settings.collectors.retain(|c|c.bundle_id!=self.group);self.selected_collector.clear();self.changed()}
            });
        });
        if let Some(row)=self.report.as_ref().and_then(|r|r.assets.iter().find(|a|a.uuid==self.asset)).cloned(){
            ui.separator();ui.strong("Addressable asset");ui.label(&row.url);ui.weak(format!("{} · {} B · {}",row.kind,row.bytes,row.uuid));
            if self.selected_entry!=self.asset{self.selected_entry=self.asset.clone();let e=self.settings.entries.iter().find(|e|e.uuid==self.asset);self.entry_address=e.and_then(|e|e.address.clone()).unwrap_or_default();self.entry_labels=e.map(|e|e.labels.join(", ")).unwrap_or_default();}
            ui.label("Address");ui.text_edit_singleline(&mut self.entry_address);ui.label("Labels (comma-separated)");ui.text_edit_singleline(&mut self.entry_labels);
            let apply=ui.button("Apply entry to draft");#[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("ab5-entry"),apply.rect));if apply.clicked(){let mut next=self.settings.clone();next.entries.retain(|e|e.uuid!=row.uuid);next.entries.push(Entry{uuid:row.uuid.clone(),kind:row.kind.clone(),address:(!self.entry_address.trim().is_empty()).then(||self.entry_address.trim().to_owned()),labels:Self::parse_list(&self.entry_labels)});next.entries.sort_by(|a,b|a.uuid.cmp(&b.uuid));
                if let Some(r)=&self.report{match addressables::validate_settings(&self.cfg,&next,r){Ok(())=>{self.settings=next;self.changed()},Err(e)=>self.message=e}}}
            ui.horizontal_wrapped(|ui|{if ui.button("Remove entry").clicked(){self.settings.entries.retain(|e|e.uuid!=row.uuid);self.selected_entry.clear();self.changed()}
                if ui.button("Locate asset").clicked(){ctx.refresh_assets();ctx.selection.set(Selection::Asset(row.url.clone()));crate::presentation::ping::ping_asset(ui.ctx(),&row.url);}
            });
            if let Some(r)=&self.report{ui.weak(format!("{} transitive dependencies",r.reachable(&row.uuid).len()));}
        }else{ui.weak("Select an asset in this group to edit its address and labels.");}
    }
    fn profile_editor(&mut self,ui:&mut egui::Ui){
        ui.heading("Build profile");
        let old=self.settings.selected.clone();
        ui.horizontal_wrapped(|ui|{
            egui::ComboBox::from_id_salt("ab5-profile").selected_text(&self.settings.selected).show_ui(ui,|ui|{for p in &self.settings.profiles{ui.selectable_value(&mut self.settings.selected,p.id.clone(),&p.id);}});
            ui.add(egui::TextEdit::singleline(&mut self.new_profile).hint_text("profile-id").desired_width(115.));
            if ui.add_enabled(self.settings.profiles.len()<16&&crate::application::export_presets::slug(&self.new_profile)&&!self.settings.profiles.iter().any(|p|p.id==self.new_profile),egui::Button::new("Clone profile")).clicked(){
                let mut p=self.profile().cloned().unwrap_or_default();p.id=std::mem::take(&mut self.new_profile);self.settings.selected=p.id.clone();self.settings.profiles.push(p);
            }
            if ui.add_enabled(self.settings.profiles.len()>1,egui::Button::new("Remove profile")).clicked(){self.settings.profiles.retain(|p|p.id!=self.settings.selected);self.settings.selected=self.settings.profiles[0].id.clone();}
        });
        if old!=self.settings.selected{self.changed();self.previous=None;self.last=None;}
        self.bf0.show(ui);
        let ids=self.groups();let group=self.group.clone();let mut warning=None;
        if let Some(p)=self.profile_mut(){
            let prev=p.clone();
            ui.horizontal_wrapped(|ui|{ui.label("Package");ui.add(egui::TextEdit::singleline(&mut p.package_id).desired_width(120.));ui.label("Generation");ui.add(egui::DragValue::new(&mut p.generation).range(1..=9_007_199_254_740_991u64));
                ui.radio_value(&mut p.mode,Mode::Debug,"Debug");ui.radio_value(&mut p.mode,Mode::Release,"Release");});
            let web_panel=ui.collapsing("Settings / Web",|ui|{
                let persist=ui.checkbox(&mut p.web.persist_data,"Persist .data to IndexedDB (default)");
                #[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("ab7-persist-data"),persist.rect));
                #[cfg(not(test))]let _=persist;
                ui.weak(if p.web.persist_data{"Verified disk cache; warm reload can reuse archives. Signed updates retain durable anti-replay journal."}else{"RAM only. Reload downloads again. Signed update admission disabled (requires durable anti-replay). Existing database is not cleared."});
                ui.label("Only works on HTML/Web (WebGL2 qualified target)");
                for (label,cap) in [("Installed payload budget (bytes)",&mut p.web.max_installed_bytes),("All .data budget (bytes)",&mut p.web.max_archive_bytes),("Boot archive closure budget (bytes)",&mut p.web.max_boot_archive_bytes)]{
                    ui.horizontal(|ui|{let mut on=cap.is_some();if ui.checkbox(&mut on,label).changed(){*cap=on.then_some(1024*1024*1024);}if let Some(v)=cap.as_mut(){ui.add(egui::DragValue::new(v).range(0..=1024*1024*1024u64));}});
                }
            });
            #[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("ab7-web-settings"),web_panel.header_response.rect));
            #[cfg(not(test))]let _=web_panel;
            ui.horizontal_wrapped(|ui|{ui.label("Packing");let before=p.packing_mode;
                let per=ui.radio_value(&mut p.packing_mode,PackingMode::PerBundle,"Per Bundle (default)");#[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("ab5-per"),per.rect));#[cfg(not(test))]let _=per;
                let all=ui.radio_value(&mut p.packing_mode,PackingMode::PackAll,"Pack All");#[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("ab5-all"),all.rect));#[cfg(not(test))]let _=all;
                let custom=ui.radio_value(&mut p.packing_mode,PackingMode::Custom,"Custom");#[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("ab5-custom"),custom.rect));#[cfg(not(test))]let _=custom;
                if p.packing_mode!=PackingMode::Custom&&!p.archive_groups.is_empty(){p.packing_mode=before;warning=Some("Clear custom assignments before changing packing mode.");}
                if p.packing_mode==PackingMode::PackAll{ui.label("Archive name");ui.add(egui::TextEdit::singleline(&mut p.pack_all_name).desired_width(100.));}
            });
            ui.horizontal_wrapped(|ui|{if ui.button("All groups").clicked(){p.selected_bundles.clear()}
                if ui.button("Choose groups").clicked()&&p.selected_bundles.is_empty(){p.selected_bundles=ids.clone();}
                ui.label(if p.selected_bundles.is_empty(){"All included"}else{"Explicit selection (main/roots always retained)"});
            });
            if !p.selected_bundles.is_empty(){ui.horizontal_wrapped(|ui|{for id in &ids{let mut on=p.selected_bundles.contains(id)||id=="main";if ui.add_enabled(id!="main",egui::Checkbox::new(&mut on,id)).changed(){if on{p.selected_bundles.push(id.clone());p.selected_bundles.sort();p.selected_bundles.dedup()}else{p.selected_bundles.retain(|b|b!=id);if p.selected_bundles.is_empty(){p.selected_bundles.push("main".into());}}}}});}
            ui.collapsing("Delivery policy for selected group",|ui|{
                let mut policy=p.policies.iter().find(|p|p.bundle_id==group).cloned().unwrap_or(DeliveryPolicy{bundle_id:group.clone(),scope:Scope::Local,channel:"builtin".into(),activation:if group=="main"{Activation::Boot}else{Activation::OnDemand}});
                let before=policy.clone();ui.horizontal_wrapped(|ui|{ui.radio_value(&mut policy.scope,Scope::Local,"Local");ui.radio_value(&mut policy.scope,Scope::Remote,"Remote (AB6)");ui.radio_value(&mut policy.activation,Activation::Boot,"Boot");ui.radio_value(&mut policy.activation,Activation::OnDemand,"On demand");ui.label("Channel");ui.text_edit_singleline(&mut policy.channel);});
                if policy!=before{p.policies.retain(|x|x.bundle_id!=group);p.policies.push(policy);}
                if ui.small_button("Default policy").clicked(){p.policies.retain(|x|x.bundle_id!=group);}
            });
            if *p!=prev{self.changed()}
        }
        if let Some(w)=warning{self.message=w.into();}
        if self.profile().is_some_and(|p|p.packing_mode==PackingMode::Custom){
            ui.weak("Drag a logical group from the tree onto an archive. Unassigned groups each produce their own .data.");
            if !self.generated_groups.is_empty(){ui.horizontal_wrapped(|ui|{ui.label("Generated shared groups (physical membership only)");for id in &self.generated_groups{let resp=ui.add(egui::Label::new(id).sense(egui::Sense::click_and_drag()));resp.dnd_set_drag_payload(GroupDrag(id.clone()));}});}
            let archives=self.profile().unwrap().archive_groups.clone();
            let mut move_request=None;
            for a in archives{let resp=ui.add(egui::Button::new(format!("{}.data  ←  {}",a.id,a.bundle_ids.join(", "))).sense(egui::Sense::click()));
                #[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new(("ab5-archive",&a.id)),resp.rect));
                if let Some(d)=crate::presentation::dnd::released::<GroupDrag>(&resp){move_request=Some((d.0.clone(),Some(a.id.clone())))}
                if resp.clicked(){move_request=Some((self.group.clone(),Some(a.id.clone())))}
            }
            ui.horizontal_wrapped(|ui|{ui.add(egui::TextEdit::singleline(&mut self.new_archive).hint_text("archive-name").desired_width(125.));
                let resp=ui.add_enabled(crate::application::export_presets::slug(&self.new_archive),egui::Button::new("Create archive with selected group"));
                if resp.clicked(){move_request=Some((self.group.clone(),Some(self.new_archive.clone())))}
                if let Some(d)=crate::presentation::dnd::released::<GroupDrag>(&resp){move_request=Some((d.0.clone(),Some(self.new_archive.clone())))}
                let resp=ui.button("Unassign selected");if resp.clicked(){move_request=Some((self.group.clone(),None))}if let Some(d)=crate::presentation::dnd::released::<GroupDrag>(&resp){move_request=Some((d.0.clone(),None))}
                if ui.button("Clear grouping").clicked(){if let Some(p)=self.profile_mut(){p.archive_groups.clear();}self.changed();}
            });
            if let Some((b,a))=move_request{if let Err(e)=self.assign_group(&b,a.as_deref()){self.message=e}}
        }
    }
}
impl Panel for AddressablesPanel{
    fn ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;if self.root!=Self::root(ctx)||(self.root.is_none()&&self.loaded.is_none()){self.worker=None;self.reload(ctx);}
        self.poll(ui,ctx);ui.heading("Addressables · Build Window");ui.weak("Windows Editor / managed WebGL2. Explicit local .data builds; remote patches and arbitrary gameplay modules are separate.");
        let busy=ctx.asset_identity_busy()||self.worker.is_some();
        ui.horizontal_wrapped(|ui|{
            let save=ui.add_enabled(!busy&&self.dirty()&&self.loaded.is_some(),egui::Button::new("Save"));#[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("ab5-save"),save.rect));if save.clicked(){self.save(ctx)}
            let discard=ui.add_enabled(!busy,egui::Button::new("Discard / Reload"));#[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("ab5-discard"),discard.rect));if discard.clicked(){self.reload(ctx)}
            if ui.add_enabled(!busy&&self.loaded.is_some(),egui::Button::new("Collect rules")).clicked(){if let Some(r)=&self.report{match addressables::collect(&self.cfg,&self.settings,r){Ok(next)=>{self.settings=next;self.changed();},Err(e)=>self.message=e}}}
            if ui.add_enabled(!busy&&self.saved(),egui::Button::new("Analyze saved")).clicked(){self.analyze(ctx)}
            if ctx.build_busy()&&ui.button("Cancel build").clicked(){ctx.cancel_build()}
            if busy{ui.spinner();}
            ui.label(if self.dirty(){"Unsaved draft"}else{"Saved"});
        });
        ui.label(&self.message);
        if self.loaded.is_none(){return}
        egui::ScrollArea::vertical().id_salt("ab5-window").show(ui,|ui|{
            ui.add_enabled_ui(!busy,|ui|{
                ui.columns(2,|cols|{self.group_tree(&mut cols[0],ctx);self.inspector(&mut cols[1],ctx)});
                ui.separator();self.profile_editor(ui);
            });
            let presets=ctx.profile.project.export_presets.presets.clone();
            let old=self.preset.clone();if !presets.iter().any(|p|p.id==self.preset){self.preset=presets.first().map(|p|p.id.clone()).unwrap_or_default();}
            ui.add_enabled_ui(!busy,|ui|{egui::ComboBox::from_id_salt("ab5-preset").selected_text(if self.preset.is_empty(){"Choose saved GD15 preset"}else{&self.preset}).show_ui(ui,|ui|{for p in &presets{ui.selectable_value(&mut self.preset,p.id.clone(),format!("{} · {:?}",p.id,p.mode));}});});
            if old!=self.preset{self.previous=None;self.last=None;self.bf1=None;self.bf2=None;self.bf3=None;}
            self.bf1_ui(ui,ctx,busy);
            self.bf2_ui(ui,ctx,busy);
            self.bf3_ui(ui,ctx,busy);
            self.bf4_ui(ui,ctx,busy); self.bf5_ui(ui,ctx,busy); self.bf6_ui(ui,busy); self.bf8_ui(ui,busy);
            ui.separator();ui.heading("Build & Analyze");
            if let Some(a)=&self.analysis{
                ui.label(format!("{} logical bundles · {} planned archives · {} source bytes",a.plan["summary"]["logicalBundles"],a.plan["summary"]["physicalArchives"],a.plan["summary"]["sourceBytes"]));
                if let Some(rows)=a.plan["archives"].as_array(){for row in rows{ui.small(format!("{}: {}",row["alias"],row["bundleIds"]));}}
                if ui.small_button("Copy advisory plan JSON").clicked(){ui.ctx().copy_text(a.plan.to_string())}
            }else{ui.weak("Analyze saved metadata to compute the checked plan; no actual packed size until Build.");}
            if let Some(r)=&self.report{for issue in r.issues.iter().take(20){ui.colored_label(egui::Color32::YELLOW,format!("{}: {} · {}",issue.kind,issue.owner,issue.detail));}}
            let compatible=presets.iter().find(|p|p.id==self.preset).zip(self.profile()).is_some_and(|(p,a)|!p.size.full_baseline&&p.size.compare_to.is_none()&&a.mode==if p.mode==crate::application::build::BuildMode::Release{Mode::Release}else{Mode::Debug});
            if !compatible{ui.weak("Choose a normal saved preset matching Addressables Debug/Release mode.");}
            let local=self.profile().is_some_and(|p|!p.policies.iter().any(|x|x.scope==Scope::Remote));if !local{ui.weak("Remote profiles can be planned, but AB6 owns remote delivery.");}
            let policy_ready=self.profile().is_none_or(|p|p.engine_features.is_none())||self.analysis.as_ref().and_then(|a|a.bf6.as_ref()).is_some_and(|r|r.value["status"]=="split-source-advisory"&&r.value["pins"]["presetId"]==self.preset);
            let ready=!busy&&self.saved()&&self.analysis.is_some()&&policy_ready&&!self.preset.is_empty()&&ctx.build_options.feature_profile_snapshot.is_some()&&compatible&&local;
            ui.weak("Evaluate a clipped WebGL2 resource-staging profile first. With BF6 enabled, saved Addressables Engine Features select the final executable; no fallback.");
            ui.horizontal_wrapped(|ui|{if ui.button("Open Export Presets").clicked(){ctx.post("open-panel",serde_json::json!({"panel":"build"}))}if ui.button("Open Feature Profiles").clicked(){ctx.post("open-panel",serde_json::json!({"panel":"feature-build-profiles"}))}});
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(ready,egui::Button::new("Build Content")).clicked(){self.queue(ctx,Action::Content)}
                if ui.add_enabled(ready,egui::Button::new("Build Player")).clicked(){self.queue(ctx,Action::Player)}
                let prev=self.previous.as_ref().is_some_and(|p|p.player()&&p.report["presetId"]==self.preset&&p.report["profileId"]==self.settings.selected&&self.profile().is_some_and(|profile|p.report["generation"].as_u64().is_some_and(|g|g<profile.generation)));
                if ui.add_enabled(ready&&prev,egui::Button::new("Update Previous (local)")).clicked(){self.queue(ctx,Action::UpdatePrevious)}
                if ui.add_enabled(!busy&&!self.preset.is_empty(),egui::Button::new("Inspect previous player")).clicked(){self.inspect("player")}
                if ui.add_enabled(!busy&&!self.preset.is_empty(),egui::Button::new("Inspect content")).clicked(){self.inspect("content")}
            });
            if let Some(o)=self.previous.as_ref(){ui.weak(format!("Pinned previous player generation {} · {}",o.report["generation"],o.report_sha256));
                if ui.add_enabled(!busy,egui::Button::new("Packed Preview (exact player)")).clicked(){if let Err(e)=crate::infrastructure::build::preview_addressable_output(o){self.message=e}}
            }
            if let Some(out)=self.last.clone(){
                ui.label(format!("Published {} · {} .data archives · {} bytes",out.report["kind"],out.report["summary"]["archives"],out.report["summary"]["archiveBytes"]));
                if let Some(t)=out.report["qualification"]["totals"].as_object(){
                    ui.label(format!("Packed installed: {} B · boot archive closure: {} B · full identity transfer: {} B",t["installedBytes"],t["bootArchiveBytes"],t["rawTransferBytes"]));
                    ui.weak(format!("Encoded full-inventory comparison (not served): gzip {} B, Brotli {} B",t["gzipTransferBytes"],t["brotliTransferBytes"]));
                    ui.weak("Memory: sample actual browser via CocosAddressableProfiler.Sample(); GPU unknown.");
                }
                ui.collapsing("AB7 / Production package (local)",|ui|{
                    ui.label("Release only; optional Ed25519 PEM. No deployment or native device certification.");
                    let input_match=self.analysis.as_ref().is_some_and(|a|a.plan["configFingerprint"]==out.report["configFingerprint"]&&a.plan["sourceFingerprint"]==out.report["sourceFingerprint"])&&self.saved();
                    ui.weak(if input_match{"Addressables input fingerprints match the saved analysis; browser/device qualification is separate."}else{"Selected output is pinned, but current Addressables inputs are not confirmed. Analyze/rebuild for current project readiness."});
                    if let Some(reason)=out.report["qualification"]["source"]["fc8BlockedReason"].as_str(){ui.weak(reason);}

                    ui.text_edit_singleline(&mut self.production_name);
                    ui.add(egui::TextEdit::singleline(&mut self.production_key).hint_text("Absolute PEM path (empty = unsigned)"));
                    let ready=!busy&&out.player()&&!out.report["qualification"]["source"]["fc8"].is_null()&&crate::application::export_presets::slug(&self.production_name);
                    if ui.add_enabled(ready,egui::Button::new("Package verified player")).clicked(){if let Some(root)=self.root.clone(){
                        let out=out.clone();let name=self.production_name.clone();let key=(!self.production_key.trim().is_empty()).then(||PathBuf::from(&self.production_key));
                        let (tx,rx)=mpsc::channel();self.worker=Some(rx);
                        std::thread::spawn(move||{let _=tx.send(crate::infrastructure::build::package_addressable_production(&root,&out,&name,key.as_deref()).map(|(p,r)|ResultKind::Production(p,r)));});
                    }}
                    if let Some((path,r))=&self.production{ui.label(path.display().to_string());ui.label(format!("Manifest SHA: {}",r["manifestSha256"]));ui.label(format!("Signer: {}",r["manifest"]["signerSha256"]));}
                });
                if let Some(n)=out.report["playerBytes"].as_u64(){ui.label(format!("Player inventory: {n} B (includes data, excludes self receipts)"));}
                ui.weak(&out.report_sha256);if let Some(rows)=out.report["archives"].as_array(){for row in rows{ui.small(format!("{}.data  {} B",row["id"].as_str().unwrap_or("?"),row["bytes"]));}}
                if !out.report["delta"].is_null(){ui.label(format!("Update: {} reused B · {} new B; changed {:?}, removed {:?}",out.report["delta"]["reusedBytes"],out.report["delta"]["newBytes"],out.report["delta"]["changed"],out.report["delta"]["removed"]));}
                ui.horizontal(|ui|{if ui.button("Open output").clicked(){ctx.open_path(&out.root)}if ui.button("Copy report JSON").clicked(){ui.ctx().copy_text(out.report.to_string())}});
            }
            ui.collapsing("AB8 · Migrate existing sealed loose export",|ui|{
                ui.weak("Read-only source, exact SHA-256, saved analyzed Addressables settings; builds a NEW archived player. Never deletes old export.");
                ui.add(egui::TextEdit::singleline(&mut self.migration_source).hint_text("Absolute legacy GD15 export directory"));
                ui.add(egui::TextEdit::singleline(&mut self.migration_pin).hint_text("Exact export-receipt.json SHA-256"));
                ui.add(egui::TextEdit::singleline(&mut self.migration_name).hint_text("New migration name"));
                let ready=!busy&&self.saved()&&self.analysis.is_some()&&PathBuf::from(&self.migration_source).is_absolute()&&self.migration_pin.len()==64&&crate::application::export_presets::slug(&self.migration_name);
                if ui.add_enabled(ready,egui::Button::new("Migrate verified export")).clicked(){if let (Some(root),Some(a))=(self.root.clone(),self.analysis.clone()){
                    let source=PathBuf::from(&self.migration_source);let pin=self.migration_pin.clone();let name=self.migration_name.clone();let types=ctx.asset_types.clone();
                    let (tx,rx)=mpsc::channel();self.worker=Some(rx);std::thread::spawn(move||{
                        let result=(||{let repo=FsAssetRepository{paths:ProjectPaths{root:root.clone()},types,max_entries:20_000};
                            let (rev,req)=crate::infrastructure::addressables::capture(&repo)?;
                            if rev.as_deref()!=Some(&a.revision)||req!=a.request{return Err("AB8 Analyze snapshot is stale".into())}
                            crate::infrastructure::build::migrate_addressable_loose(&root,&source,&pin,&name,&req).map(|(o,r)|ResultKind::Migration(o,r))
                        })();let _=tx.send(result);
                    });
                }}
                if let Some((out,r))=&self.migration{ui.label(format!("Migration SHA: {}",r["manifestSha256"]));ui.label(out.root.display().to_string());
                    if ui.button("Open migrated player").clicked(){ctx.open_path(&out.root)}
                    if ui.add_enabled(!busy,egui::Button::new("Preview migrated player")).clicked(){if let Err(e)=crate::infrastructure::build::preview_addressable_output(out){self.message=e}}
                }
            });
            self.updates(ui,ctx,busy);
            for row in ctx.export_history.iter().filter(|r|r.archived){ui.label(format!("{} · {:?} · {}",row.preset.id,row.state,row.message));}
            if let Some(s)=ctx.build_stage(){ui.weak(s.label());}
        });
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::infrastructure::layout_save_fixture::LayoutSaveFixture;
    use egui::{Event,Id,Modifiers,PointerButton,Pos2,RawInput,Rect};
    #[test]
    fn ab5_window_pointer_save_discard_reopen_and_group_move(){
        let f=LayoutSaveFixture::new();let mut ctx=f.open();let reg=crate::extension::registry::Registries::default();
        let gui=egui::Context::default();let mut panel=AddressablesPanel::default();
        let frame=|ctx:&mut EditorContext,panel:&mut AddressablesPanel,events:Vec<Event>|{
            let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1400.,1400.))),focused:true,events,..Default::default()},|ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
        };
        let click=|ctx:&mut EditorContext,panel:&mut AddressablesPanel,id:&str|{
            let pos=gui.data(|d|d.get_temp::<Rect>(Id::new(id))).expect("AB5 control exists").center();frame(ctx,panel,vec![Event::PointerMoved(pos)]);
            for pressed in [true,false]{frame(ctx,panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
        };
        frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
        let scene_before=f.bytes();let path=f.root().join("settings/asset-bundles.json");assert!(!path.exists(),"read-only opening must not create settings");
        click(&mut ctx,&mut panel,"ab5-save");assert!(path.is_file(),"actual pointer save: {}",panel.message);
        let prior=std::fs::read(&path).unwrap();
        click(&mut ctx,&mut panel,"ab5-all");assert_eq!(panel.profile().unwrap().packing_mode,PackingMode::PackAll);assert_eq!(std::fs::read(&path).unwrap(),prior);
        click(&mut ctx,&mut panel,"ab5-discard");assert_eq!(panel.profile().unwrap().packing_mode,PackingMode::PerBundle);
        click(&mut ctx,&mut panel,"ab5-all");click(&mut ctx,&mut panel,"ab5-save");
        let reopened=BundleStore::new(f.root().to_owned()).load().unwrap();assert_eq!(reopened.addressables.unwrap().profiles[0].packing_mode,PackingMode::PackAll);
        click(&mut ctx,&mut panel,"ab5-custom");assert_eq!(panel.profile().unwrap().packing_mode,PackingMode::Custom);
        panel.assign_group("main",Some("one")).unwrap();panel.assign_group("main",Some("two")).unwrap();
        assert_eq!(panel.profile().unwrap().archive_groups,vec![ArchiveGroup{id:"two".into(),bundle_ids:vec!["main".into()]}]);
        let folder=ctx.asset("db://assets/scenes").unwrap().clone();panel.cfg.bundles.push(BundleDefinition{id:"levels".into(),root:RecentAsset{uuid:folder.uuid,url:folder.url},dependencies:vec!["main".into()]});panel.refresh_report(&ctx);
        panel.assign_group("levels",Some("levels-data")).unwrap();
        frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
        let from=gui.data(|d|d.get_temp::<Rect>(Id::new(("ab5-group","main")))).unwrap().center();
        let to=gui.data(|d|d.get_temp::<Rect>(Id::new(("ab5-archive","levels-data")))).unwrap().center();
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(from)]);
        frame(&mut ctx,&mut panel,vec![Event::PointerButton{pos:from,button:PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE}]);
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(from+egui::vec2(15.,0.))]);
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(to)]);
        frame(&mut ctx,&mut panel,vec![Event::PointerButton{pos:to,button:PointerButton::Primary,pressed:false,modifiers:Modifiers::NONE}]);
        assert_eq!(panel.profile().unwrap().archive_groups,vec![ArchiveGroup{id:"levels-data".into(),bundle_ids:vec!["levels".into(),"main".into()]}],"real drag must move physical assignment");
        // Invalid group/name leaves draft unchanged.
        assert!(panel.assign_group("absent",Some("two")).is_err());assert!(panel.assign_group("main",Some("../outside")).is_err());
        click(&mut ctx,&mut panel,"ab5-save");let doc=BundleStore::new(f.root().to_owned()).load().unwrap();assert_eq!(doc.addressables.unwrap().profiles[0].archive_groups[0].id,"levels-data");
        // Real checkbox: detached until Save, then reopen the RAM-only policy.
        let before=std::fs::read(&path).unwrap();
        click(&mut ctx,&mut panel,"ab7-web-settings");
        for _ in 0..15{frame(&mut ctx,&mut panel,vec![]);}
        click(&mut ctx,&mut panel,"ab7-persist-data");
        assert!(!panel.profile().unwrap().web.persist_data);assert_eq!(std::fs::read(&path).unwrap(),before);
        click(&mut ctx,&mut panel,"ab5-save");
        assert!(!BundleStore::new(f.root().to_owned()).load().unwrap().addressables.unwrap().profiles[0].web.persist_data);
        click(&mut ctx,&mut panel,"ab5-discard");assert!(!panel.profile().unwrap().web.persist_data);
        assert_eq!(f.bytes(),scene_before); // source never written by metadata window
    }
}
