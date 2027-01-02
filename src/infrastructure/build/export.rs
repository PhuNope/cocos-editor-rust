//! GD15 standalone managed package: stable inputs, explicit extra resources,
//! sealed byte inventory, transactional publication. No arbitrary scripts.
use std::{collections::BTreeMap,fs,io::Read,path::{Path,PathBuf},time::Instant};
#[cfg(test)] use std::collections::BTreeSet;
use serde::{Deserialize,Serialize};
pub(crate) mod readiness;
mod resources;
mod installed;
mod size_report;
pub(crate) mod production_package;
pub(crate) mod addressable;
use sha2::{Digest,Sha256};
use crate::{application::{asset_bundles::{self},build::{BuildControl,BuildMode,BuildReport,BuildStage},export_presets::{Request,ExportReport},ports::{AssetRepository,SceneRepository}},
    infrastructure::{asset_bundles::BundleStore,asset_identity::{self,plain_asset},fs_repos::{FsAssetRepository,FsSceneRepository,ProjectPaths}}};
use super::output::StagedOutput;
const MAX_TOTAL:u64=256*1024*1024;
const MAX_FILE:u64=32*1024*1024;
const MAX_SOURCE:u64=1024*1024*1024;
const SERVER:&str=include_str!("../../../data/templates/export-server.mjs");
const LAUNCH:&str="@echo off\r\nsetlocal\r\nnode \"%~dp0export-server.mjs\" --open\r\nif errorlevel 1 pause\r\n";
fn digest(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct FileRecord{path:String,bytes:u64,sha256:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceRecord{uuid:String,url:String,bundle:String,path:String,bytes:u64,sha256:String}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt{version:u32,target:String,#[serde(default,skip_serializing_if="Option::is_none")]feature_profile:Option<crate::domain::feature_profiles::BuildIntent>,preset:crate::application::export_presets::Preset,scene_url:String,source_sha256:String,settings_sha256:String,files:Vec<FileRecord>,total_bytes:u64}
fn file_hash(path:&Path,limit:u64,control:&BuildControl)->Result<(u64,String),String>{
    let meta=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !plain_asset(&meta)||!meta.is_file()||meta.len()>limit{return Err(format!("Invalid or oversized export source {}",path.display()))}
    let mut f=fs::File::open(path).map_err(|e|e.to_string())?;
    let mut hash=Sha256::new();let mut buf=[0u8;65536];let mut count=0;
    loop{control.checkpoint()?;let n=f.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break}count+=n as u64;if count>limit{return Err("Export source byte budget exceeded".into())}hash.update(&buf[..n]);}
    if count!=meta.len(){return Err("Export source changed during read".into())}
    Ok((count,format!("{:x}",hash.finalize())))
}
fn settings_fingerprint(preset:&crate::application::export_presets::Preset,systems:&crate::domain::runtime_systems::Config,
    audio:&crate::domain::audio_mixer::Mixer,design:(f64,f64),bundles:&crate::application::asset_bundles::BundleConfig)->Result<String,String>{
    Ok(digest(&serde_json::to_vec(&(preset,systems,audio,design,bundles)).map_err(|e|e.to_string())?))
}
fn source_fingerprint(repo:&FsAssetRepository,assets:&[crate::domain::asset::AssetInfo],control:&BuildControl)->Result<String,String>{
    let mut inventory=BTreeMap::new();let mut total=0;
    for a in assets.iter().filter(|a|!a.is_dir&&!a.editor_only){
        let path=asset_identity::plain_path(&repo.paths,&a.url)?;
        let (n,sha)=file_hash(&path,MAX_SOURCE-total,control)?;total+=n;
        if n!=a.size{return Err(format!("Asset size changed: {}",a.url))}
        if inventory.insert((a.url.clone(),false),(a.uuid.clone(),n,sha)).is_some(){return Err("Duplicate asset URL".into())}
        // Native Effect identity and other Cocos import metadata are source inputs.
        let mut name=path.as_os_str().to_os_string();name.push(".meta");
        let mp=PathBuf::from(name);
        if mp.try_exists().map_err(|e|e.to_string())?{
            let (n,sha)=file_hash(&mp,(MAX_SOURCE-total).min(2*1024*1024),control)?;total+=n;
            inventory.insert((a.url.clone(),true),(String::new(),n,sha));
        }
    }
    Ok(digest(&serde_json::to_vec(&inventory.into_iter().collect::<Vec<_>>()).map_err(|e|e.to_string())?))
}
fn put(root:&Path,records:&mut Vec<FileRecord>,path:&str,bytes:&[u8],total:&mut u64)->Result<(),String>{
    if bytes.len() as u64>MAX_FILE||records.len()>=8192{return Err("Export artifact exceeds budget".into())}
    *total=total.checked_add(bytes.len() as u64).filter(|v|*v<=MAX_TOTAL).ok_or("Export exceeds 256 MiB budget")?;
    let dest=root.join(path);fs::create_dir_all(dest.parent().ok_or("Invalid artifact path")?).map_err(|e|e.to_string())?;
    use std::io::Write;
    let mut f=fs::OpenOptions::new().create_new(true).write(true).open(dest).map_err(|e|e.to_string())?;
    f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())?;
    records.push(FileRecord{path:path.into(),bytes:bytes.len() as u64,sha256:digest(bytes)});Ok(())
}
fn plain_dir(path:&Path)->Result<(),String>{
    fs::create_dir_all(path).map_err(|e|e.to_string())?;
    let m=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !m.is_dir()||!plain_asset(&m){return Err("Export directory is not plain".into())}Ok(())
}
#[cfg(any(test,windows,target_os="linux"))]
pub(super) fn run(paths:&ProjectPaths,req:Request,control:&BuildControl)->Result<BuildReport,String>{
    let started=Instant::now();req.preset.validate()?;control.advance(BuildStage::Enumerating)?;
    let Request{archived,feature_profile,mut preset,snapshot,scene_revision,asset_types,bundle_config}=req;
    crate::domain::semantic::managed_authoring::reject_scene(&snapshot.scene)?;
    let repo=FsAssetRepository{paths:paths.clone(),types:asset_types,max_entries:20_000};
    if let Some(intent)=&archived{
        intent.validate(&preset)?;
        if feature_profile.is_none(){return Err("AB5 needs evaluated clipped WebGL2 profile".into())}
        addressable::recapture(&repo,intent,control)?;
        // Exact profile-selected logical groups (including main/address roots
        // and transitive dependencies) replace only this detached preset's
        // pack set; never mutate the saved GD15 preset.
        preset.bundles=intent.selected_packs()?;
    }
    let scene_repo=FsSceneRepository{paths:paths.clone()};
    let url=snapshot.scene_url.clone().ok_or("Saved export scene required")?;
    let identities=asset_identity::Index::load(&paths.root)?;
    let assets=repo.scan()?;
    let clipping=if let Some(intent)=&feature_profile{
        // Existing managed V2 runtime does not execute arbitrary project
        // scripts. Never silently drop an authored script in a clipped game.
        if assets.iter().any(|a|!a.is_dir&&!a.editor_only&&
            a.url.rsplit_once('.').is_some_and(|(_,ext)|matches!(ext.to_ascii_lowercase().as_str(),"ts"|"tsx"|"js"|"jsx"|"mjs"|"cjs")&&!a.url.ends_with(".d.ts"))){
            return Err("FC3 managed player cannot execute arbitrary gameplay scripts; M/E integration required".into())
        }
        Some(crate::infrastructure::feature_profiles::verify_build_intent(&paths.root,intent,preset.mode,control)?)
    }else{None};
    let scene=assets.iter().filter(|a|a.uuid==preset.scene_uuid).collect::<Vec<_>>();
    if scene.len()!=1||scene[0].url!=url||scene[0].editor_only||scene[0].is_dir||scene[0].asset_type!="scene"||scene_repo.revision(&url)?!=Some(scene_revision){return Err("Export scene changed since queue submission".into())}
    let bundle_store=BundleStore::new(paths.root.clone());
    if bundle_store.load()?.config!=bundle_config{return Err("Bundle settings changed since queue submission".into())}
    let audit=asset_bundles::build_report(&repo,&bundle_config)?;
    if (preset.size.full_baseline||preset.size.compare_to.is_some())&&clipping.is_none(){return Err("FC6 measurement baseline/comparison requires clipped WebGL2 intent".into())}
    let include=if clipping.is_some(){let selected=if preset.size.full_baseline{audit.bundles.iter().map(|b|b.id.clone()).collect()}else{preset.bundles.clone()};resources::selected_packs(&audit,&selected)?}else{crate::application::export_presets::plan_packs(&audit,&preset.bundles)?.included};
    if archived.is_some()&&!audit.assets.iter().any(|a|a.url==url&&include.contains(&a.bundle)){return Err("AB5 startup scene group is excluded by selected Addressables profile".into())}
    let resource_plan=clipping.as_ref().map(|s|resources::evaluate(&paths.root,s,&audit,&url,&include,control)).transpose()?;
    let source_sha256=source_fingerprint(&repo,&assets,control)?;
    let comparison_settings=size_report::comparison_settings(&preset,&snapshot,&bundle_config)?;
    let settings_sha256=settings_fingerprint(&preset,&snapshot.runtime_systems,&snapshot.audio_mixer,snapshot.design,&bundle_config)?;
    // All paths below are created only after user requested the export.
    let build=paths.root.join("build");plain_dir(&build)?;
    let parent=build.join("exports");plain_dir(&parent)?;
    let published=if let Some(intent)=&archived{addressable::prepare_parent(&paths.root,&preset.id,&intent.request.profile_id,intent.action.kind())?}else{parent.join(&preset.id)};
    let prior=if let Some(intent)=&archived{
        match fs::symlink_metadata(&published){
            Ok(m)=>{
                if !plain_asset(&m)||!m.is_dir(){return Err("AB5 existing output is not a plain directory".into())}
                let previous=addressable::inspect_controlled(&paths.root,&preset.id,&intent.request.profile_id,intent.action.kind(),control)?;
                let p=intent.request.config.profiles.iter().find(|p|p.id==intent.request.profile_id).ok_or("AB5 selected profile removed")?;
                if previous.report["packageId"]!=p.package_id{return Err("AB5 previous package identity differs; choose another profile".into())}
                if intent.previous_pin.as_ref().is_some_and(|pin|pin!=&previous.report_sha256){return Err("AB5 pinned previous report changed".into())}
                if intent.action==crate::application::addressable_build::Action::UpdatePrevious&&previous.report["generation"].as_u64().is_none_or(|g|g>=p.generation){return Err("AB5 Update Previous requires newer generation".into())}
                Some(previous)
            }
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{if intent.previous_pin.is_some(){return Err("AB5 pinned previous output is missing".into())}None},
            Err(e)=>return Err(e.to_string()),
        }
    }else{
        match fs::symlink_metadata(&published){
            Ok(m)=>{
                if !plain_asset(&m)||!m.is_dir(){return Err("Export destination is not a plain directory".into())}
                let old=crate::infrastructure::web_compilation::read_plain(&published.join("export-receipt.json"),2*1024*1024).map_err(|_|"Existing destination is not an owned GD15 export; choose another preset ID")?;
                let prior:serde_json::Value=serde_json::from_slice(&old).map_err(|_|"Existing export receipt invalid; retain previous directory")?;
                if prior["version"]!=1||prior["target"]!="webgl2"||prior["preset"]["id"]!=preset.id{return Err("Existing destination is not an owned GD15 export".into())}
            }
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
            Err(e)=>return Err(e.to_string())
        }
        None
    };
    let tx=StagedOutput::begin(&published)?;
    let loose_dir;
    let out=if archived.is_some(){
        loose_dir=tx.stage().parent().ok_or("AB5 stage parent missing")?.join("loose");
        fs::create_dir(&loose_dir).map_err(|e|e.to_string())?;&loose_dir
    }else{tx.stage()};
    // Stage returns detached exact bytes; cannot launch or mutate project.
    let artifacts=crate::infrastructure::game_runtime_stage::TrustedGameStage::prepare_export_with_features(snapshot,&paths.root,&assets,preset.mode==BuildMode::Release,control,clipping.clone(),preset.size.full_baseline)?;
    let mut records=vec![];let mut total=0;
    for path in artifacts.files(){control.checkpoint()?;let bytes=artifacts.asset(path).ok_or("Missing staged byte record")?;
        if resource_plan.is_some(){resources::reject_native(path,bytes)?;}
        put(out,&mut records,path,bytes,&mut total)?;}
    let mut runtime_bytes=total;
    let fc6_context=size_report::context(&preset,&url,&comparison_settings,&source_sha256,clipping.as_ref(),&artifacts,&records)?;
    let mut resources=vec![];
    if let Some(plan)=&resource_plan{
        let mut objects=BTreeMap::new();
        for row in plan.plan.rows.iter().filter(|r|r.decision=="keep"){
            control.checkpoint()?;
            let url=format!("db://{}",row.path);
            let bytes=repo.read_resource_bytes(&url,16*1024*1024)?;
            if bytes.len() as u64!=row.bytes||digest(&bytes)!=row.sha256||repo.identity_for_url(&url)?!=row.uuid{return Err("FC4 resource changed since admission".into())}
            resources::reject_native(&row.path,&bytes)?;
            if row.path.rsplit_once('.').is_some_and(|(_,ext)|matches!(ext.to_ascii_lowercase().as_str(),"scene"|"fire"|"prefab"|"asset")){crate::domain::semantic::managed_authoring::reject_payload(&bytes)?;}
            let path=row.artifact.clone().ok_or("FC4 missing kept object")?;
            if let Some(n)=objects.insert(path.clone(),row.bytes){if n!=row.bytes{return Err("FC4 object collision".into())}}
            else{put(out,&mut records,&path,&bytes,&mut total)?;}
            resources.push(ResourceRecord{uuid:row.uuid.clone(),url,bundle:row.bundle.clone(),path,bytes:row.bytes,sha256:row.sha256.clone()});
        }
        let intent=feature_profile.as_ref().ok_or("FC4 clipping intent missing")?;
        resources::verify_inventory(&plan.raw,&resources,&records,&intent.profile_id,&intent.cache_key,&url)?;
        if total-runtime_bytes!=plan.plan.summary.physical_bytes{return Err("FC4 measured physical bytes mismatch".into())}
    }else{
        for a in audit.assets.iter().filter(|a|include.contains(&a.bundle)){
            control.checkpoint()?;
            if crate::application::export_presets::script_asset(a){continue}
            if !crate::domain::audio_mixer::uuid_valid(&a.uuid)||!crate::application::export_presets::slug(&a.bundle){return Err("Nonportable resource identity".into())}
            let bytes=repo.read_resource_bytes(&a.url,16*1024*1024)?;
            if a.url.rsplit_once('.').is_some_and(|(_,ext)|matches!(ext.to_ascii_lowercase().as_str(),"scene"|"fire"|"prefab"|"asset")){crate::domain::semantic::managed_authoring::reject_payload(&bytes)?;}
            if bytes.len() as u64!=a.bytes||repo.identity_for_url(&a.url)?!=a.uuid{return Err("Resource changed during export".into())}
            let path=format!("resources/{}/{}.bin",a.bundle,a.uuid);
            put(out,&mut records,&path,&bytes,&mut total)?;
            resources.push(ResourceRecord{uuid:a.uuid.clone(),url:a.url.clone(),bundle:a.bundle.clone(),path,bytes:bytes.len() as u64,sha256:digest(&bytes)});
        }
    }
    let resource_bytes=total-runtime_bytes;
    let resource_count=resources.len();
    if let Some(plan)=&resource_plan{put(out,&mut records,"fc4-plan.json",plan.raw.as_bytes(),&mut total)?;}
    let manifest=serde_json::to_vec(&resources).map_err(|e|e.to_string())?;
    put(out,&mut records,"resource-manifest.json",&manifest,&mut total)?;
    if let Some(plan)=&resource_plan{
        let intent=feature_profile.as_ref().ok_or("FC5 clipping intent missing")?;
        let physical:serde_json::Value=serde_json::from_slice(artifacts.asset("fc3-receipt.json").ok_or("FC5 missing FC3 receipt")?).map_err(|e|e.to_string())?;
        let installed=installed::make(&physical,&plan.plan,&records,&digest(&manifest),&digest(plan.raw.as_bytes()),&intent.profile_id,&intent.cache_key)?;
        let raw=serde_json::to_vec(&installed).map_err(|e|e.to_string())?;
        if raw.len()>4*1024*1024{return Err("FC5 installed manifest quota".into())}
        if installed["enabled"]==true{
            let config=installed::config_with_pin(artifacts.asset("config.json").ok_or("FC5 config missing")?,&installed,&raw)?;
            let index=records.iter_mut().find(|r|r.path=="config.json").ok_or("FC5 config record missing")?;
            total=total-index.bytes+config.len() as u64;runtime_bytes=runtime_bytes-index.bytes+config.len() as u64;
            if total>MAX_TOTAL{return Err("FC5 configuration byte budget".into())}
            fs::write(out.join("config.json"),&config).map_err(|e|e.to_string())?;
            index.bytes=config.len() as u64;index.sha256=digest(&config);
        }
        put(out,&mut records,"fc5-installed.json",&raw,&mut total)?;
    }
    put(out,&mut records,"fc6-context.json",&fc6_context,&mut total)?;
    put(out,&mut records,"export-server.mjs",SERVER.as_bytes(),&mut total)?;
    put(out,&mut records,"run-web.cmd",LAUNCH.as_bytes(),&mut total)?;
    records.sort_by(|a,b|a.path.cmp(&b.path));
    let receipt=Receipt{version:1,target:"webgl2".into(),feature_profile:feature_profile.clone(),preset:preset.clone(),scene_url:url.clone(),source_sha256:source_sha256.clone(),settings_sha256,files:records,total_bytes:total};
    let bytes=serde_json::to_vec(&receipt).map_err(|e|e.to_string())?;
    if bytes.len()>2*1024*1024{return Err("Export receipt exceeds budget".into())}
    let sha=digest(&bytes);
    fs::write(out.join("export-receipt.json"),&bytes).map_err(|e|e.to_string())?;
    // Reconcile current source bytes, identities, saved scene and metadata immediately before publish.
    if scene_repo.revision(&url)?!=Some(scene_revision)||bundle_store.load()?.config!=bundle_config
        ||source_fingerprint(&repo,&repo.scan()?,control)?!=source_sha256{return Err("Export inputs changed; previous output retained".into())}
    for r in &receipt.files{if file_hash(&out.join(&r.path),MAX_FILE,control)?!=(r.bytes,r.sha256.clone()){return Err("Staged artifact changed".into())}}
    identities.verify_current()?;
    if let Some(intent)=&feature_profile{
        let latest=crate::infrastructure::feature_profiles::verify_build_intent(&paths.root,intent,preset.mode,control)?;
        if clipping.as_ref().is_none_or(|before|before.raw!=latest.raw){return Err("FC3 inputs changed during compilation; previous output retained".into())}
        let audit_now=asset_bundles::build_report(&repo,&bundle_store.load()?.config)?;
        let latest_plan=resources::evaluate(&paths.root,&latest,&audit_now,&url,&include,control)?;
        if resource_plan.as_ref().is_none_or(|before|before.raw!=latest_plan.raw){return Err("FC4 resource closure changed; previous output retained".into())}
    }
    let mut measured=size_report::measure(&paths.root,out,&preset,&receipt,&bytes,control)?;
    // The analyzer can take time; don't publish an output tied to changed
    // sources or tampered staged bytes after the measured budget gate.
    if source_fingerprint(&repo,&repo.scan()?,control)?!=source_sha256||scene_repo.revision(&url)?!=Some(scene_revision)||bundle_store.load()?.config!=bundle_config{return Err("FC6 source changed during measurement; previous output retained".into())}
    for r in &receipt.files{if file_hash(&out.join(&r.path),MAX_FILE,control)?!=(r.bytes,r.sha256.clone()){return Err("FC6 staged artifact changed during measurement".into())}}
    if fs::read(out.join("export-receipt.json")).map_err(|e|e.to_string())?!=bytes{return Err("FC6 staged receipt changed".into())}
    identities.verify_current()?;
    if let Some(intent)=&feature_profile{
        let latest=crate::infrastructure::feature_profiles::verify_build_intent(&paths.root,intent,preset.mode,control)?;
        if clipping.as_ref().is_none_or(|s|s.raw!=latest.raw){return Err("FC6 profile changed during size measurement; previous output retained".into())}
    }
    if let Some(c)=&measured.summary.comparison{
        let baseline=preset.size.compare_to.as_ref().ok_or("FC6 missing baseline id")?;
        let actual=crate::infrastructure::web_compilation::read_plain(&parent.join(baseline).join("export-receipt.json"),2*1024*1024)?;
        if digest(&actual)!=c.baseline_receipt_sha256{return Err("FC6 baseline changed before publication".into())}
    }
    if let Some(intent)=&archived{
        let staged=addressable::stage(&paths.root,out,&sha,tx.stage(),intent,&published,control)?;
        addressable::recapture(&repo,intent,control)?;
        if source_fingerprint(&repo,&repo.scan()?,control)?!=source_sha256||scene_repo.revision(&url)?!=Some(scene_revision)||bundle_store.load()?.config!=bundle_config{return Err("AB5 source changed during archive packaging; previous output retained".into())}
        identities.verify_current()?;
        if let Some(i)=&feature_profile{
            let latest=crate::infrastructure::feature_profiles::verify_build_intent(&paths.root,i,preset.mode,control)?;
            if clipping.as_ref().is_none_or(|s|s.raw!=latest.raw){return Err("AB5 feature snapshot changed before publication".into())}
        }
        match &prior{
            Some(old)=>{addressable::verify(&published,&old.report_sha256,control)?;}
            None=>{if fs::symlink_metadata(&published).is_ok(){return Err("AB5 output appeared before publication".into())}}
        }
        fs::remove_dir_all(out).map_err(|e|e.to_string())?; // owned loose staging only
        let pin=staged.report_sha256.clone();let report=staged.report.clone();
        let data_bytes=report["summary"]["archiveBytes"].as_u64().ok_or("AB5 archive byte evidence missing")?;
        let count=report["summary"]["sourceAssets"].as_u64().unwrap_or(0) as usize;
        let installed=report["qualification"]["totals"]["installedBytes"].as_u64().ok_or("AB7 packed size evidence missing")?;
        if report["qualification"]["budget"]["passed"]!=true||installed<data_bytes{return Err("AB7 packed size budget/report mismatch".into())}
        control.advance(BuildStage::Publishing)?;
        tx.publish_checked(|root|addressable::verify(root,&pin,&BuildControl::default()).map(|_|()))?;

        let output=crate::application::addressable_build::Output{root:published.clone(),report_sha256:pin.clone(),report};
        return Ok(BuildReport{out_dir:published.clone(),millis:started.elapsed().as_millis(),export:Some(ExportReport{archive:Some(output),preset,receipt_sha256:pin,runtime_bytes:installed-data_bytes,resource_bytes:data_bytes,resource_count:count,total_bytes:installed,launch:published,size_report:None}),warnings:vec!["AB7 packed payload size and budgets measured, exact Packed Preview; loose staging not published. Device qualification is separate.".into()],..Default::default()})
    }
    control.advance(BuildStage::Publishing)?;tx.publish()?;
    let mut size_warnings=vec![];
    if let Err(e)=measured.save(&paths.root,&preset,&sha){size_warnings.push(format!("FC6 package published; report sidecar could not be saved: {e}"))}
    size_warnings.push(format!("FC6 measured installed {} B; raw/gzip/Brotli served bodies {}/{}/{} B.",measured.summary.totals.installed_bytes,measured.summary.totals.raw_transfer_bytes,measured.summary.totals.gzip_transfer_bytes,measured.summary.totals.brotli_transfer_bytes));

    let launch=published.join("run-web.cmd");
    Ok(BuildReport{out_dir:published.clone(),millis:started.elapsed().as_millis(),export:Some(ExportReport{archive:None,preset,receipt_sha256:sha,runtime_bytes,resource_bytes,resource_count,total_bytes:total,launch,size_report:Some(measured.summary)}),warnings:[size_warnings,vec![if feature_profile.is_some(){format!("FC4: {} kept aliases, {} unique bytes, {} unreachable source bytes, {} deduplicated bytes. Reached shader variants/font glyphs retained; native targets unqualified.",resource_count,resource_bytes,resource_plan.as_ref().map_or(0,|p|p.plan.summary.pruned_bytes),resource_plan.as_ref().map_or(0,|p|p.plan.summary.deduplicated_bytes))}else{"Managed WebGL2: no arbitrary user scripts/native platform packager. Extra resources are raw sealed files, not runtime-loaded bundles.".into()}]].concat(),..Default::default()})
}
#[cfg(not(any(test,windows,target_os="linux")))]
pub(super) fn run(_: &ProjectPaths,_:Request,_:&BuildControl)->Result<BuildReport,String>{Err("Export presets require supported Editor host".into())}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn bundle_closure_checks_declared_dependencies(){
        use crate::application::{asset_bundles::{BundleSummary,ReportIssue,BundleReport},export_presets::plan_packs};
        let mut r=BundleReport{version:1,coverage:String::new(),bundles:vec![
            BundleSummary{id:"main".into(),root:"db://assets".into(),assets:0,source_bytes:0,declared:vec!["shared".into()]},
            BundleSummary{id:"shared".into(),root:"db://assets/shared".into(),assets:0,source_bytes:0,declared:vec![]}],
            assets:vec![],edges:vec![],bundle_edges:vec![],issues:vec![],parsed_sources:0};
        let selected=BTreeSet::from(["main".into()]);
        assert_eq!(plan_packs(&r,&selected).unwrap().included,BTreeSet::from(["main".into(),"shared".into()]));
        r.issues.push(ReportIssue{kind:"cycle".into(),owner:"shared".into(),detail:"cycle".into()});
        assert!(plan_packs(&r,&selected).is_err());
    }
}

/// Explicit independent local launch in a visible console. The server validates
/// every artifact before opening a loopback port. Refuse changed launcher code.
pub(crate) fn launch(output:&Path,expected:&str)->Result<(),String>{
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        let meta=fs::symlink_metadata(output).map_err(|e|e.to_string())?;
        if !meta.is_dir()||!plain_asset(&meta){return Err("Invalid export directory".into())}
        let receipt=crate::infrastructure::web_compilation::read_plain(&output.join("export-receipt.json"),2*1024*1024)?;
        if digest(&receipt)!=expected{return Err("Export receipt changed; rebuild before launch".into())}
        let script=output.join("export-server.mjs");
        let bytes=crate::infrastructure::web_compilation::read_plain(&script,128*1024)?;
        if bytes!=SERVER.as_bytes(){return Err("Export launcher changed; rebuild before launch".into())}
        let node=std::env::var_os("COCOS_MANAGED_GAME_NODE").map(PathBuf::from).filter(|p|p.is_absolute()&&p.is_file()).ok_or("Configure trusted COCOS_MANAGED_GAME_NODE")?;
        // CREATE_NEW_CONSOLE: interactive console remains visible until user closes it.
        std::process::Command::new(node).arg(script).arg("--open").arg("--receipt").arg(expected).env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
            .creation_flags(0x00000010).spawn().map_err(|e|format!("Cannot launch export: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))] {let _=(output,expected);Err("Use the Windows Editor or node export-server.mjs explicitly".into())}
}

#[cfg(all(test,any(windows,target_os="linux")))]
mod actual_tests{
    use super::*;
    use crate::{application::{EditorContext,profile::EditorProfile,export_presets::{Catalog,Preset,JobState},asset_bundles::{BundleConfig,BundleDefinition},recent_assets::RecentAsset},
        domain::asset::{AssetTypeDecl,AssetTypeTable,uuid_for_url},infrastructure::{fs_repos::FsSettingsStore,build::FsBuilder,programs::SystemLauncher,host_process::{RunDirectory,wait_controlled_checked}}};
    #[test]
    #[ignore="requires paired Engine, exact FC2 planner, locked ccbuild, pinned TS and actual Chromium"]
    fn actual_fc3_clipped_export_queue(){
        use crate::{application::feature_profiles::FeatureProfilesHost,domain::feature_profiles::{Profiles,BuildIntent},infrastructure::feature_profiles::Host};
        let root=RunDirectory::create().unwrap();let paths=ProjectPaths{root:root.0.clone()};
        fs::create_dir_all(root.0.join("assets")).unwrap();
        fs::create_dir_all(root.0.join("settings")).unwrap();
        let png:&[u8]=&[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,222,0,0,0,12,73,68,65,84,120,156,99,208,136,218,2,0,1,228,1,55,224,116,100,228,0,0,0,0,73,69,78,68,174,66,96,130];
        let unused_png:&[u8]=&[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,222,0,0,0,12,73,68,65,84,120,156,99,184,36,39,7,0,2,212,1,15,177,149,141,209,0,0,0,0,73,69,78,68,174,66,96,130];
        for name in ["live.png","alias.png","page.png"]{fs::write(root.0.join("assets").join(name),png).unwrap();}
        fs::write(root.0.join("assets/unused.png"),unused_png).unwrap();
        fs::write(root.0.join("assets/font.fnt"),b"info face=\"FC4\" size=16\npage id=0 file=\"page.png\"\nchars count=1\nchar id=65 x=0 y=0 width=1 height=1\n").unwrap();
        fs::write(root.0.join("assets/keep.chunk"),b"// preserved shader chunk\n").unwrap();
        fs::write(root.0.join("assets/drop.chunk"),b"// unused shader chunk\n").unwrap();
        fs::write(root.0.join("settings/feature-discovery.json"),br#"{"version":1,"preserveAssets":["assets/live.png","assets/alias.png","assets/font.fnt","assets/keep.chunk"]}"#).unwrap();
        let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"scene".into(),label:"Scene".into(),extensions:vec!["scene".into()],icon:String::new(),color:None}]};
        let scene_repo=FsSceneRepository{paths:paths.clone()};let url="db://assets/level.scene";
        let scene=crate::infrastructure::game_runtime_stage::generic_camera_snapshot().scene;
        scene_repo.save(url,&scene).unwrap();
        let repo=FsAssetRepository{paths:paths.clone(),types:types.clone(),max_entries:100};
        let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(scene_repo),Box::new(repo));
        ctx.asset_types=types;ctx.refresh_assets();ctx.set_settings_store(Box::new(FsSettingsStore::new(paths.clone())));
        ctx.set_builder(Box::new(FsBuilder{paths:paths.clone()}),Box::new(SystemLauncher));
        let preset=Preset{id:"clipped".into(),target:crate::application::export_presets::Target::Webgl2,scene_uuid:uuid_for_url(url),mode:BuildMode::Release,bundles:BTreeSet::new(),size:Default::default()};
        ctx.save_export_presets(&Catalog::default(),Catalog{version:1,presets:vec![preset.clone()]}).unwrap();
        let c=Host.catalog().unwrap();let mut p=c.new_profile("fc3".into()).unwrap();p.target="web-webgl2".into();p.architecture="browser".into();p.distribution="static-web".into();p.mode="release".into();p.selection.insert("remote-content".into(),"preserve".into());
        let original=Host.load(&root.0).unwrap();let draft=Profiles{version:1,profiles:vec![p.clone()],selected:Some(p.id.clone())};
        let saved=Host.save(&root.0,&original,&draft,&c).unwrap();let snapshot=Host.evaluate(&root.0,&p,&c,None).unwrap();
        assert_eq!(snapshot.receipt.discovery.open_findings,0,"{}",snapshot.raw);
        assert!(!snapshot.receipt.inputs.required.iter().any(|id|id=="audio"),"Default mixer alone is not runtime demand");
        let intent=BuildIntent{profile_id:p.id.clone(),cache_key:snapshot.receipt.cache_key.clone()};
        ctx.build_options.feature_profile_snapshot=Some(intent.clone());
        assert!(ctx.build_options.validate_module_mode().is_err(),"ordinary Build must never fall back");
        let wait=|ctx:&mut EditorContext|{let deadline=Instant::now()+std::time::Duration::from_secs(720);while ctx.poll_build(){assert!(Instant::now()<deadline,"FC3 queue timeout");std::thread::sleep(std::time::Duration::from_millis(50));}};
        ctx.queue_exports(&["clipped".into()]).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Complete,"{}",ctx.export_history[0].message);
        let out=ctx.export_history[0].output.as_ref().unwrap().clone();
        let physical:serde_json::Value=serde_json::from_slice(&fs::read(out.join("fc3-receipt.json")).unwrap()).unwrap();
        assert_eq!(physical["cacheKey"],intent.cache_key);assert_eq!(physical["strictConsumerDiagnostics"],0);
        let installed_raw=fs::read(out.join("fc5-installed.json")).unwrap();
        let installed:serde_json::Value=serde_json::from_slice(&installed_raw).unwrap();
        let config:serde_json::Value=serde_json::from_slice(&fs::read(out.join("config.json")).unwrap()).unwrap();
        assert_eq!(installed["enabled"],true);assert_eq!(config["fc5InstalledSha256"],digest(&installed_raw));
        assert_eq!(installed["capabilities"]["logical"].as_array().unwrap().iter().any(|x|x=="remote-content"),true);
        assert!(out.join("fc5-resource-loader.mjs").is_file());
        let raw=fs::read_to_string(out.join("fc4-plan.json")).unwrap();
        let report:serde_json::Value=serde_json::from_str(&raw).unwrap();
        let manifest:Vec<ResourceRecord>=serde_json::from_slice(&fs::read(out.join("resource-manifest.json")).unwrap()).unwrap();
        for name in ["level.scene","live.png","alias.png","font.fnt","page.png","keep.chunk"]{assert!(manifest.iter().any(|r|r.url==format!("db://assets/{name}")),"Missing {name}");}
        for name in ["unused.png","drop.chunk"]{assert!(!manifest.iter().any(|r|r.url==format!("db://assets/{name}")),"Unpruned {name}");}
        let object=|name:&str|manifest.iter().find(|r|r.url==format!("db://assets/{name}")).unwrap().path.clone();
        assert_eq!(object("live.png"),object("alias.png"));assert_eq!(object("live.png"),object("page.png"));
        assert_eq!(report["summary"]["deduplicatedBytes"],2*png.len());
        assert!(report["summary"]["prunedBytes"].as_u64().unwrap()>0);
        assert_eq!(fs::read(out.join(object("live.png"))).unwrap(),png);
        assert!(!out.join(format!("resources/shared/{}.bin",digest(unused_png))).exists());
        let old=fs::read(out.join("export-receipt.json")).unwrap();
        let node=std::env::var_os("COCOS_MANAGED_GAME_NODE").unwrap();let engine=PathBuf::from(std::env::var_os("COCOS_MANAGED_GAME_ENGINE").unwrap());
        let mut child=std::process::Command::new(node).arg(engine.join("scripts/managed-game/qualify-export.mjs")).arg(&out)
            .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").spawn().unwrap();
        assert!(wait_controlled_checked(&mut child,None,std::time::Duration::from_secs(120),"FC3 actual selected WebGL2",||Ok(())).unwrap().success());
        // Even a change to a pruned source invalidates the exact capture.
        fs::write(root.0.join("assets/unused.png"),png).unwrap();
        ctx.queue_exports(&["clipped".into()]).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Failed);
        assert!(ctx.export_history[0].message.contains("stale"));
        assert_eq!(fs::read(out.join("export-receipt.json")).unwrap(),old);
        fs::write(root.0.join("assets/unused.png"),unused_png).unwrap();
        let mut changed=draft.clone();changed.profiles[0].label="Changed".into();Host.save(&root.0,&saved,&changed,&c).unwrap();
        ctx.queue_exports(&["clipped".into()]).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Failed);assert!(ctx.export_history[0].message.contains("stale"));
        assert_eq!(fs::read(out.join("export-receipt.json")).unwrap(),old);
        if let Some(path)=std::env::var_os("COCOS_FC4_EDITOR_EVIDENCE"){
            let path=PathBuf::from(path);fs::write(&path,raw).unwrap();
            fs::write(path.with_file_name("fc4-export-receipt.json"),&old).unwrap();
            fs::write(path.with_file_name("fc4-resource-manifest.json"),serde_json::to_vec(&manifest).unwrap()).unwrap();
            fs::write(path.with_file_name("fc5-installed-editor.json"),installed_raw).unwrap();
        }
        if let Some(path)=std::env::var_os("COCOS_FC3_EDITOR_EVIDENCE"){fs::write(path,serde_json::to_vec(&physical).unwrap()).unwrap();}
    }
    #[test]
    #[ignore="requires paired Engine, exact FC2 planner, locked compiler and trusted FC6 analyzer"]
    fn actual_fc6_full_baseline_budget_queue(){
        use crate::{application::{feature_profiles::FeatureProfilesHost,export_presets::SizeOptions},domain::feature_profiles::{Profiles,BuildIntent},infrastructure::feature_profiles::Host};
        let root=RunDirectory::create().unwrap();let paths=ProjectPaths{root:root.0.clone()};
        fs::create_dir_all(root.0.join("assets")).unwrap();fs::create_dir_all(root.0.join("settings")).unwrap();
        fs::write(root.0.join("assets/keep.txt"),b"same content").unwrap();
        fs::write(root.0.join("assets/alias.txt"),b"same content").unwrap();
        fs::write(root.0.join("assets/unused.txt"),"unreferenced raw resource ".repeat(4096)).unwrap();
        fs::write(root.0.join("settings/feature-discovery.json"),br#"{"version":1,"preserveAssets":["assets/keep.txt","assets/alias.txt"]}"#).unwrap();
        let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"scene".into(),label:"Scene".into(),extensions:vec!["scene".into()],icon:String::new(),color:None}]};
        let scene_repo=FsSceneRepository{paths:paths.clone()};let url="db://assets/level.scene";scene_repo.save(url,&crate::infrastructure::game_runtime_stage::generic_camera_snapshot().scene).unwrap();
        let repo=FsAssetRepository{paths:paths.clone(),types:types.clone(),max_entries:100};
        let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(scene_repo),Box::new(repo));
        ctx.asset_types=types;ctx.refresh_assets();ctx.set_settings_store(Box::new(FsSettingsStore::new(paths.clone())));
        ctx.set_builder(Box::new(FsBuilder{paths:paths.clone()}),Box::new(SystemLauncher));
        let full=Preset{id:"full".into(),target:crate::application::export_presets::Target::Webgl2,scene_uuid:uuid_for_url(url),mode:BuildMode::Release,bundles:BTreeSet::new(),size:SizeOptions{full_baseline:true,..Default::default()}};
        let mut clip=Preset{id:"clip".into(),size:SizeOptions{compare_to:Some("full".into()),..Default::default()},..full.clone()};
        let mut saved=Catalog{version:1,presets:vec![full.clone(),clip.clone()]};ctx.save_export_presets(&Catalog::default(),saved.clone()).unwrap();
        let c=Host.catalog().unwrap();let mut p=c.new_profile("fc6".into()).unwrap();p.target="web-webgl2".into();p.architecture="browser".into();p.distribution="static-web".into();p.mode="release".into();
        Host.save(&root.0,&Host.load(&root.0).unwrap(),&Profiles{version:1,profiles:vec![p.clone()],selected:Some(p.id.clone())},&c).unwrap();
        let evaluate=|ctx:&mut EditorContext|{let s=Host.evaluate(&root.0,&p,&c,None).unwrap();assert_eq!(s.receipt.discovery.open_findings,0,"{}",s.raw);ctx.build_options.feature_profile_snapshot=Some(BuildIntent{profile_id:p.id.clone(),cache_key:s.receipt.cache_key});};
        let wait=|ctx:&mut EditorContext|{let deadline=Instant::now()+std::time::Duration::from_secs(720);while ctx.poll_build(){assert!(Instant::now()<deadline,"FC6 queue timeout");std::thread::sleep(std::time::Duration::from_millis(50));}};
        evaluate(&mut ctx);ctx.queue_exports(&["full".into()]).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Complete,"{}",ctx.export_history[0].message);
        let baseline=ctx.export_history[0].receipt_sha256.clone().unwrap();
        let base_size=ctx.export_history[0].size_report.as_ref().unwrap().totals.installed_bytes;
        assert!(ctx.export_history[0].size_report.as_ref().unwrap().report_path.as_ref().unwrap().is_file());
        clip.size.baseline_sha256=Some(baseline.clone());clip.size.max_increase_bytes.insert("installedBytes".into(),0);clip.size.limits.insert("native.rawBytes".into(),0);
        let next=Catalog{version:1,presets:vec![full.clone(),clip.clone()]};ctx.save_export_presets(&saved,next.clone()).unwrap();saved=next;
        evaluate(&mut ctx);ctx.queue_exports(&["clip".into()]).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Complete,"{}",ctx.export_history[0].message);
        let report=ctx.export_history[0].size_report.as_ref().unwrap();assert!(report.totals.installed_bytes<base_size);
        assert_eq!(report.comparison.as_ref().unwrap().baseline_kind,"full-baseline");
        assert!(report.comparison.as_ref().unwrap().deltas["installedBytes"]<0);
        let evidence=fs::read(report.report_path.as_ref().unwrap()).unwrap();
        let out=ctx.export_history[0].output.as_ref().unwrap().clone();let old=fs::read(out.join("export-receipt.json")).unwrap();
        let pin=ctx.export_history[0].receipt_sha256.clone().unwrap();
        let candidate=production_package::package_production(&root.0,"clip",&pin).unwrap();
        assert!(candidate.path.join("game/engine/cc.js").is_file());
        assert_eq!(fs::read(candidate.path.join("game/export-receipt.json")).unwrap(),old);
        let manifest=fs::read(candidate.path.join("package.json")).unwrap();
        assert_eq!(digest(&manifest),candidate.manifest_sha256);
        assert!(production_package::package_production(&root.0,"clip",&"0".repeat(64)).is_err());
        assert_eq!(fs::read(candidate.path.join("package.json")).unwrap(),manifest);
        assert!(production_package::package_production(&root.0,"full",&baseline).is_err());
        assert_eq!(production_package::production_matrix().unwrap()["targets"].as_array().unwrap().len(),8);
        if let Some(path)=std::env::var_os("COCOS_FC8_EDITOR_EVIDENCE"){fs::write(path,manifest).unwrap();}
        clip.size.limits.insert("installedBytes".into(),1);
        ctx.save_export_presets(&saved,Catalog{version:1,presets:vec![full,clip]}).unwrap();
        evaluate(&mut ctx);ctx.queue_exports(&["clip".into()]).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Failed);assert!(ctx.export_history[0].message.contains("size budget exceeded"),"{}",ctx.export_history[0].message);
        assert_eq!(fs::read(out.join("export-receipt.json")).unwrap(),old);
        if let Some(path)=std::env::var_os("COCOS_FC6_EDITOR_EVIDENCE"){fs::write(path,evidence).unwrap();}
    }
    #[test]
    #[ignore="requires paired Engine, exact FC2 planner, compiler and Chromium"]
    fn actual_ab5_archive_queue_and_preview(){
        use crate::{application::{addressable_build::{Action,Intent},feature_profiles::FeatureProfilesHost},domain::{content_addressables::planner::{Settings,PackingMode,ArchiveGroup,Entry},feature_profiles::{Profiles,BuildIntent}},infrastructure::feature_profiles::Host};
        let root=RunDirectory::create().unwrap();let paths=ProjectPaths{root:root.0.clone()};
        for dir in ["assets/levels","assets/ui","settings"]{fs::create_dir_all(root.0.join(dir)).unwrap();}
        fs::write(root.0.join("assets/main.txt"),b"main data").unwrap();fs::write(root.0.join("assets/levels/level.txt"),b"level data").unwrap();fs::write(root.0.join("assets/ui/ui.txt"),b"ui data").unwrap();
        let types=AssetTypeTable{types:[("scene","scene"),("text","txt")].into_iter().map(|(id,ext)|AssetTypeDecl{id:id.into(),label:id.into(),extensions:vec![ext.into()],icon:String::new(),color:None}).collect()};
        let scene_repo=FsSceneRepository{paths:paths.clone()};let url="db://assets/level.scene";scene_repo.save(url,&crate::infrastructure::game_runtime_stage::generic_camera_snapshot().scene).unwrap();
        let repo=FsAssetRepository{paths:paths.clone(),types:types.clone(),max_entries:100};repo.migrate_identities().unwrap();
        let mut config=BundleConfig::default();for id in ["levels","ui"]{let u=format!("db://assets/{id}");config.bundles.push(BundleDefinition{id:id.into(),root:RecentAsset{uuid:repo.identity_for_url(&u).unwrap(),url:u},dependencies:vec![]});}
        let mut settings=Settings::default();settings.profiles[0].packing_mode=PackingMode::PackAll;settings.profiles[0].package_id="ab5-fixture".into();
        settings.entries.push(Entry{uuid:repo.identity_for_url("db://assets/levels/level.txt").unwrap(),kind:"text".into(),address:Some("level/one".into()),labels:vec!["levels".into()]});
        let store=BundleStore::new(root.0.clone());store.save_addressables(&store.load().unwrap(),&config,&settings,&repo).unwrap();
        let scene_uuid=repo.identity_for_url(url).unwrap();
        let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(scene_repo),Box::new(FsAssetRepository{paths:paths.clone(),types:types.clone(),max_entries:100}));
        ctx.asset_types=types;ctx.refresh_assets();ctx.set_settings_store(Box::new(FsSettingsStore::new(paths.clone())));ctx.set_builder(Box::new(FsBuilder{paths:paths.clone()}),Box::new(SystemLauncher));
        let preset=Preset{id:"packed".into(),target:crate::application::export_presets::Target::Webgl2,scene_uuid,mode:BuildMode::Release,bundles:BTreeSet::new(),size:Default::default()};
        ctx.save_export_presets(&Catalog::default(),Catalog{version:1,presets:vec![preset]}).unwrap();
        let catalog=Host.catalog().unwrap();let mut fp=catalog.new_profile("ab5".into()).unwrap();fp.target="web-webgl2".into();fp.architecture="browser".into();fp.distribution="static-web".into();fp.mode="release".into();
        Host.save(&root.0,&Host.load(&root.0).unwrap(),&Profiles{version:1,profiles:vec![fp.clone()],selected:Some(fp.id.clone())},&catalog).unwrap();
        let evaluate=|ctx:&mut EditorContext|{let s=Host.evaluate(&root.0,&fp,&catalog,None).unwrap();assert_eq!(s.receipt.discovery.open_findings,0,"{}",s.raw);ctx.build_options.feature_profile_snapshot=Some(BuildIntent{profile_id:fp.id.clone(),cache_key:s.receipt.cache_key});};
        let build_intent=|action,pin|{let (revision,request)=crate::infrastructure::addressables::capture(&repo).unwrap();Intent{action,saved_revision:revision.unwrap(),request,previous_pin:pin}};
        let wait=|ctx:&mut EditorContext|{let deadline=Instant::now()+std::time::Duration::from_secs(720);while ctx.poll_build(){assert!(Instant::now()<deadline,"AB5 queue timeout");std::thread::sleep(std::time::Duration::from_millis(50));}};
        assert!(ctx.queue_default_exports(&["packed".into()]).unwrap_err().contains("no loose fallback"));
        evaluate(&mut ctx);ctx.queue_addressable_export("packed",build_intent(Action::Content,None)).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Complete,"{}",ctx.export_history[0].message);
        let content=ctx.export_history[0].archive.clone().unwrap();assert_eq!(content.report["kind"],"content");assert_eq!(content.report["summary"]["archives"],1);
        ctx.queue_default_exports(&["packed".into()]).unwrap();wait(&mut ctx);
        assert!(ctx.export_history[0].archived,"AB8 saved Addressables must select packed player");
        assert_eq!(ctx.export_history[0].state,JobState::Complete,"{}",ctx.export_history[0].message);let player=ctx.export_history[0].archive.clone().unwrap();assert_eq!(player.report["kind"],"player");
        assert_eq!(content.report["archives"],player.report["archives"],"content/player physical parity");assert!(player.root.join("game/content/game.data").is_file());assert!(!player.root.join("game/scene.json").exists());assert!(!root.0.join("build/exports/packed").exists());assert!(!player.root.join("loose").exists());
        let pin=player.report_sha256.clone();
        fn copy_fixture_dir(from:&Path,to:&Path){fs::create_dir_all(to).unwrap();for e in fs::read_dir(from).unwrap(){let e=e.unwrap();let dest=to.join(e.file_name());if e.file_type().unwrap().is_dir(){copy_fixture_dir(&e.path(),&dest)}else{assert!(e.file_type().unwrap().is_file());fs::copy(e.path(),dest).unwrap();}}}
        if let Some(path)=std::env::var_os("COCOS_AB5_EDITOR_OUTPUT"){let p=PathBuf::from(path);copy_fixture_dir(&player.root,&p.join("pack-all"));copy_fixture_dir(&content.root,&p.join("pack-all-content"));addressable::verify(&p.join("pack-all"),&pin,&BuildControl::default()).unwrap();}
        let node=std::env::var_os("COCOS_MANAGED_GAME_NODE").unwrap();let engine=PathBuf::from(std::env::var_os("COCOS_MANAGED_GAME_ENGINE").unwrap());
        let evidence=std::env::var_os("COCOS_AB5_EDITOR_EVIDENCE").map(PathBuf::from).unwrap_or(root.0.join("ab5-preview.json"));
        let mut child=std::process::Command::new(&node).arg(engine.join("scripts/content-addressables/ab5-browser.mjs")).arg(&player.root).arg(&evidence).arg(&pin).env_remove("NODE_OPTIONS").env_remove("NODE_PATH").spawn().unwrap();
        assert!(wait_controlled_checked(&mut child,None,std::time::Duration::from_secs(150),"AB5 exact packed preview",||Ok(())).unwrap().success());
        settings.profiles[0].generation=2;settings.profiles[0].packing_mode=PackingMode::Custom;settings.profiles[0].archive_groups=vec![ArchiveGroup{id:"frontend".into(),bundle_ids:vec!["main".into(),"ui".into()]}];
        store.save_addressables(&store.load().unwrap(),&config,&settings,&repo).unwrap();fs::write(root.0.join("assets/levels/level.txt"),b"level data v2").unwrap();evaluate(&mut ctx);
        ctx.queue_addressable_export("packed",build_intent(Action::UpdatePrevious,Some(pin))).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Complete,"{}",ctx.export_history[0].message);let updated=ctx.export_history[0].archive.clone().unwrap();assert_eq!(updated.report["generation"],2);assert_eq!(updated.report["summary"]["archives"],2);assert!(updated.report["delta"]["newBytes"].as_u64().unwrap()>0);
        fs::write(evidence.with_file_name("ab5-editor-update.json"),serde_json::to_vec_pretty(&updated.report).unwrap()).unwrap();
        if let Some(path)=std::env::var_os("COCOS_AB5_EDITOR_OUTPUT"){let p=PathBuf::from(path);copy_fixture_dir(&updated.root,&p.join("custom"));addressable::verify(&p.join("custom"),&updated.report_sha256,&BuildControl::default()).unwrap();}
        let previous=fs::read(updated.root.join("ab5-report.json")).unwrap();let stale=build_intent(Action::Player,None);fs::write(root.0.join("assets/levels/level.txt"),b"changed after capture").unwrap();
        ctx.queue_addressable_export("packed",stale).unwrap();wait(&mut ctx);assert_eq!(ctx.export_history[0].state,JobState::Failed);assert_eq!(fs::read(updated.root.join("ab5-report.json")).unwrap(),previous);
        fs::write(root.0.join("assets/levels/level.txt"),b"level data v2").unwrap();
        ctx.queue_addressable_export("packed",build_intent(Action::Player,None)).unwrap();ctx.cancel_build();wait(&mut ctx);assert_eq!(ctx.export_history[0].state,JobState::Cancelled);assert_eq!(fs::read(updated.root.join("ab5-report.json")).unwrap(),previous);
        // AB7 actual packed cap must fail before publication; previous output is exact.
        settings.profiles[0].web.max_archive_bytes=Some(1);
        store.save_addressables(&store.load().unwrap(),&config,&settings,&repo).unwrap();evaluate(&mut ctx);
        ctx.queue_addressable_export("packed",build_intent(Action::Player,None)).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Failed);assert!(ctx.export_history[0].message.contains("packed size budget exceeded"));
        assert_eq!(fs::read(updated.root.join("ab5-report.json")).unwrap(),previous);

        // AB8 explicit diagnostic loose route remains independent; migrate exact
        // sealed prior export using current saved metadata without deleting it.
        settings.profiles[0].web.max_archive_bytes=None;
        store.save_addressables(&store.load().unwrap(),&config,&settings,&repo).unwrap();
        let old_catalog=ctx.profile.project.export_presets.clone();let mut next=old_catalog.clone();
        next.presets[0].bundles=["main".into(),"levels".into(),"ui".into()].into_iter().collect();
        ctx.save_export_presets(&old_catalog,next).unwrap();evaluate(&mut ctx);
        ctx.queue_exports(&["packed".into()]).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Complete,"{}",ctx.export_history[0].message);assert!(!ctx.export_history[0].archived);
        let loose=ctx.export_history[0].output.clone().unwrap();let loose_pin=ctx.export_history[0].receipt_sha256.clone().unwrap();let raw=fs::read(loose.join("export-receipt.json")).unwrap();
        let (_,request)=crate::infrastructure::addressables::capture(&repo).unwrap();
        let (migration,manifest)=addressable::migrate_loose(&root.0,&loose,&loose_pin,"ab8-migrated",&request).unwrap();
        assert!(migration.player());assert_eq!(manifest["manifest"]["legacySourceRetained"],true);assert_eq!(fs::read(loose.join("export-receipt.json")).unwrap(),raw);
        assert!(addressable::migrate_loose(&root.0,&loose,&loose_pin,"ab8-migrated",&request).is_err());assert_eq!(fs::read(updated.root.join("ab5-report.json")).unwrap(),previous);
        if let Some(path)=std::env::var_os("COCOS_AB8_EDITOR_EVIDENCE"){fs::write(path,serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();}
        println!("AB8 native Editor default packed, explicit diagnostic and exact migration / rollback PASS.");

    }
    #[test]
    #[ignore="requires paired Engine, actual BF6 saved policy compile and Chromium"]
    fn actual_bf6_saved_default_queue(){
        use crate::{application::feature_profiles::FeatureProfilesHost,domain::{content_addressables::planner::{Settings,PackingMode,Entry,EngineFeatures,EngineBaseline,EngineFeatureMode},feature_profiles::{Profiles,BuildIntent}},infrastructure::feature_profiles::Host};
        let root=RunDirectory::create().unwrap();let paths=ProjectPaths{root:root.0.clone()};
        for dir in ["assets/levels","assets/ui","settings"]{fs::create_dir_all(root.0.join(dir)).unwrap();}
        fs::write(root.0.join("assets/main.txt"),b"main data").unwrap();fs::write(root.0.join("assets/levels/level.txt"),b"level data").unwrap();fs::write(root.0.join("assets/ui/ui.txt"),b"ui data").unwrap();
        let types=AssetTypeTable{types:[("scene","scene"),("text","txt")].into_iter().map(|(id,ext)|AssetTypeDecl{id:id.into(),label:id.into(),extensions:vec![ext.into()],icon:String::new(),color:None}).collect()};
        let scene_repo=FsSceneRepository{paths:paths.clone()};let url="db://assets/level.scene";scene_repo.save(url,&crate::infrastructure::game_runtime_stage::generic_camera_snapshot().scene).unwrap();
        let repo=FsAssetRepository{paths:paths.clone(),types:types.clone(),max_entries:100};repo.migrate_identities().unwrap();
        let mut config=BundleConfig::default();for id in ["levels","ui"]{let u=format!("db://assets/{id}");config.bundles.push(BundleDefinition{id:id.into(),root:RecentAsset{uuid:repo.identity_for_url(&u).unwrap(),url:u},dependencies:vec![]});}
        let mut settings=Settings::default();settings.profiles[0].packing_mode=PackingMode::PerBundle;settings.profiles[0].package_id="bf6-native".into();
        settings.entries.push(Entry{uuid:repo.identity_for_url("db://assets/levels/level.txt").unwrap(),kind:"text".into(),address:Some("level/one".into()),labels:vec!["levels".into()]});
        let mut policy=EngineFeatures{baseline:EngineBaseline::BundleLazy,..Default::default()};policy.set(Some("levels"),"audio",Some(EngineFeatureMode::Include));policy.set(Some("ui"),"graphics",Some(EngineFeatureMode::Include));settings.profiles[0].engine_features=Some(policy);
        let store=BundleStore::new(root.0.clone());store.save_addressables(&store.load().unwrap(),&config,&settings,&repo).unwrap();
        let scene_uuid=repo.identity_for_url(url).unwrap();
        let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(scene_repo),Box::new(FsAssetRepository{paths:paths.clone(),types:types.clone(),max_entries:100}));
        ctx.asset_types=types;ctx.refresh_assets();ctx.set_settings_store(Box::new(FsSettingsStore::new(paths.clone())));ctx.set_builder(Box::new(FsBuilder{paths:paths.clone()}),Box::new(SystemLauncher));
        let preset=Preset{id:"packed".into(),target:crate::application::export_presets::Target::Webgl2,scene_uuid,mode:BuildMode::Release,bundles:BTreeSet::new(),size:Default::default()};
        ctx.save_export_presets(&Catalog::default(),Catalog{version:1,presets:vec![preset]}).unwrap();
        let catalog=Host.catalog().unwrap();let mut fp=catalog.new_profile("ab5".into()).unwrap();fp.target="web-webgl2".into();fp.architecture="browser".into();fp.distribution="static-web".into();fp.mode="release".into();
        Host.save(&root.0,&Host.load(&root.0).unwrap(),&Profiles{version:1,profiles:vec![fp.clone()],selected:Some(fp.id.clone())},&catalog).unwrap();
        let evaluate=|ctx:&mut EditorContext|{let s=Host.evaluate(&root.0,&fp,&catalog,None).unwrap();assert_eq!(s.receipt.discovery.open_findings,0,"{}",s.raw);ctx.build_options.feature_profile_snapshot=Some(BuildIntent{profile_id:fp.id.clone(),cache_key:s.receipt.cache_key});};

        let wait=|ctx:&mut EditorContext|{let deadline=Instant::now()+std::time::Duration::from_secs(1500);while ctx.poll_build(){assert!(Instant::now()<deadline,"BF6 queue timeout");std::thread::sleep(std::time::Duration::from_millis(50));}};
        evaluate(&mut ctx);ctx.queue_default_exports(&["packed".into()]).unwrap();wait(&mut ctx);
        assert_eq!(ctx.export_history[0].state,JobState::Complete,"{}",ctx.export_history[0].message);let player=ctx.export_history[0].archive.clone().unwrap();
        assert_eq!(player.report["bf6"]["baseline"],"bundle-lazy");assert!(player.report["bf6"]["bootBytes"].as_u64().unwrap()<player.report["bf6"]["totalEngineBytes"].as_u64().unwrap());
        assert!(!player.root.join("game/engine/cc.js").exists());let old=fs::read(player.root.join("ab5-report.json")).unwrap();
        let saved=store.load().unwrap();assert_eq!(saved.addressables.as_ref().unwrap().profiles[0].engine_features,settings.profiles[0].engine_features);
        fn copy_fixture_dir(from:&Path,to:&Path){fs::create_dir_all(to).unwrap();for e in fs::read_dir(from).unwrap(){let e=e.unwrap();let dest=to.join(e.file_name());if e.file_type().unwrap().is_dir(){copy_fixture_dir(&e.path(),&dest)}else{assert!(e.file_type().unwrap().is_file());fs::copy(e.path(),dest).unwrap();}}}
        if let Some(path)=std::env::var_os("COCOS_BF6_EDITOR_OUTPUT"){let p=PathBuf::from(path);fs::create_dir_all(&p).unwrap();copy_fixture_dir(&player.root,&p.join("player"));fs::write(p.join("report-pin.txt"),&player.report_sha256).unwrap();}
        // A stale captured request is rejected by the existing transaction, preserving previous output.
        let (revision,request)=crate::infrastructure::addressables::capture(&repo).unwrap();let stale=crate::application::addressable_build::Intent{action:crate::application::addressable_build::Action::Player,saved_revision:revision.unwrap(),request,previous_pin:None};
        settings.profiles[0].engine_features.as_mut().unwrap().set(Some("levels"),"audio",Some(EngineFeatureMode::ForceBoot));store.save_addressables(&store.load().unwrap(),&config,&settings,&repo).unwrap();evaluate(&mut ctx);ctx.queue_addressable_export("packed",stale).unwrap();wait(&mut ctx);assert_eq!(ctx.export_history[0].state,JobState::Failed);assert_eq!(fs::read(player.root.join("ab5-report.json")).unwrap(),old);
    }
    #[test]
    #[ignore="requires paired Engine, Node and actual Chromium"]
    fn actual_gd15_export_queue(){
        let root=RunDirectory::create().unwrap();let paths=ProjectPaths{root:root.0.clone()};
        fs::create_dir_all(root.0.join("assets/extra")).unwrap();
        fs::create_dir_all(root.0.join("assets/excluded")).unwrap();
        fs::create_dir_all(root.0.join("assets/Editor")).unwrap();
        fs::write(root.0.join("assets/extra/data.bin"),[5,4,3,2,1]).unwrap();
        fs::write(root.0.join("assets/excluded/skip.bin"),b"not packed").unwrap();
        fs::write(root.0.join("assets/Editor/secret.bin"),b"editor only").unwrap();
        let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"scene".into(),label:"Scene".into(),extensions:vec!["scene".into()],icon:String::new(),color:None}]};
        let scene_repo=FsSceneRepository{paths:paths.clone()};
        let scene=crate::infrastructure::game_runtime_stage::generic_camera_snapshot().scene;
        let url="db://assets/level.scene";
        scene_repo.save(url,&scene).unwrap();
        let source=fs::read(root.0.join("assets/level.scene")).unwrap();
        let repo=FsAssetRepository{paths:paths.clone(),types:types.clone(),max_entries:100};
        let store=BundleStore::new(root.0.clone());
        let cfg=BundleConfig{version:1,main_dependencies:vec![],bundles:vec![BundleDefinition{id:"extra".into(),root:RecentAsset{uuid:uuid_for_url("db://assets/extra"),url:"db://assets/extra".into()},dependencies:vec![]}]};
        store.save(&store.load().unwrap(),&cfg,&repo).unwrap();
        let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(scene_repo),Box::new(repo));
        ctx.asset_types=types;ctx.refresh_assets();ctx.set_settings_store(Box::new(FsSettingsStore::new(paths.clone())));
        ctx.set_builder(Box::new(FsBuilder{paths:paths.clone()}),Box::new(SystemLauncher));
        let make=|id:&str,mode|Preset{id:id.into(),target:crate::application::export_presets::Target::Webgl2,scene_uuid:uuid_for_url(url),mode,bundles:BTreeSet::from(["extra".into()]),size:Default::default()};
        let presets=Catalog{version:1,presets:vec![make("debug",BuildMode::Debug),make("release",BuildMode::Release),make("cancelled",BuildMode::Debug)]};
        ctx.save_export_presets(&Catalog::default(),presets.clone()).unwrap();
        let project=fs::read(root.0.join("settings/project.json")).unwrap();
        ctx.queue_exports(&["debug".into(),"release".into(),"cancelled".into()]).unwrap();
        ctx.cancel_queued_export(2);
        let deadline=Instant::now()+std::time::Duration::from_secs(600);
        while ctx.poll_build(){assert!(Instant::now()<deadline,"Export queue deadline");std::thread::sleep(std::time::Duration::from_millis(50));}
        assert_eq!(ctx.export_history[2].state,JobState::Cancelled);
        assert!(!root.0.join("build/exports/cancelled").exists());
        let node=std::env::var_os("COCOS_MANAGED_GAME_NODE").unwrap();
        let engine=PathBuf::from(std::env::var_os("COCOS_MANAGED_GAME_ENGINE").unwrap());
        let mut sizes=vec![];
        for row in &ctx.export_history[..2]{
            assert_eq!(row.state,JobState::Complete,"{}: {}",row.preset.id,row.message);
            let output=row.output.as_ref().unwrap();
            let manifest:serde_json::Value=serde_json::from_slice(&fs::read(output.join("resource-manifest.json")).unwrap()).unwrap();
            assert_eq!(manifest.as_array().unwrap().len(),1);
            let item=&manifest[0];
            assert_eq!(item["url"],"db://assets/extra/data.bin");
            assert_eq!(fs::read(output.join(item["path"].as_str().unwrap())).unwrap(),[5,4,3,2,1]);
            sizes.push(fs::metadata(output.join("engine/cc.js")).unwrap().len());
            let mut child=std::process::Command::new(&node).arg(engine.join("scripts/managed-game/qualify-export.mjs")).arg(output)
                .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").spawn().unwrap();
            assert!(wait_controlled_checked(&mut child,None,std::time::Duration::from_secs(100),"GD15 actual standalone Web",||Ok(())).unwrap().success());
        }
        assert!(sizes[1]<sizes[0],"Release compiler must compress actual Engine bytes");
        assert_eq!(fs::read(root.0.join("assets/level.scene")).unwrap(),source);
        assert_eq!(fs::read(root.0.join("settings/project.json")).unwrap(),project);
        assert_eq!(ctx.profile.project.export_presets,presets);
        let (health,readiness_request)=crate::application::production_readiness::capture(&ctx).unwrap();
        let readiness=crate::application::production_readiness::inspect(health,readiness_request,&BuildControl::default()).unwrap();
        use crate::application::production_readiness::State;
        assert_eq!(readiness.evidence.exports.iter().map(|e|e.state).collect::<Vec<_>>(),
            vec![State::SessionMatched,State::SessionMatched,State::Missing]);
        assert_eq!(readiness.overall,"blocked"); // cancelled third preset, never a release certification
        println!("GD15 queue Debug/Release actual Web exports, cancelled third, exact resource packet, compression and immutable project verified");
    }
}
