//! Inspect GD15 output without executing launcher/engine or mutating a project.
//! SHA equality means integrity relative to that digest, never release signing.
use super::{digest,file_hash,source_fingerprint,settings_fingerprint,Receipt,ResourceRecord,resources,installed,MAX_FILE,MAX_TOTAL,SERVER,LAUNCH};
use crate::{
 application::{asset_bundles::{self,BundleConfig},build::BuildControl,production_readiness::{Evidence,ExportEvidence,Request,State},
     export_presets::{Preset,plan_packs},ports::{AssetRepository,SceneRepository},profile::ProjectProfile},
 infrastructure::{asset_bundles::BundleStore,asset_identity::{self,plain_asset},fs_repos::{FsAssetRepository,FsSceneRepository,ProjectPaths},web_compilation::read_plain},
};
use std::{collections::BTreeSet,fs,path::{Path,PathBuf}};
const RECEIPT:&str="export-receipt.json";
const MAX_RECEIPT:u64=2*1024*1024;
fn hash_ok(s:&str)->bool{s.len()==64&&s.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'))}
fn segment_ok(s:&str)->bool{
    if s.is_empty()||!s.as_bytes()[0].is_ascii_lowercase()&&!s.as_bytes()[0].is_ascii_digit()
        ||s.ends_with('.')||!s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'.'|b'_'|b'-')){return false;}
    let stem=s.split('.').next().unwrap_or("");
    !matches!(stem,"con"|"prn"|"aux"|"nul")
        && !(stem.len()==4&&(stem.starts_with("com")||stem.starts_with("lpt"))&&stem.as_bytes()[3].is_ascii_digit())
}
fn path_ok(s:&str)->bool{
    s.len()<=240&&s.split('/').count()<=64&&s.split('/').all(segment_ok)
}
fn dir(path:&Path)->Result<bool,String>{
    match fs::symlink_metadata(path){
        Ok(m) if m.is_dir()&&plain_asset(&m)=>Ok(true),
        Ok(_)=>Err(format!("Not a plain directory: {}",path.display())),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(false),
        Err(e)=>Err(e.to_string()),
    }
}
fn file(path:&Path,limit:u64)->Result<Vec<u8>,String>{
    let m=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !m.is_file()||!plain_asset(&m)||m.len()>limit {return Err("Invalid or oversized evidence file".into());}
    let bytes=read_plain(path,limit)?;
    if bytes.len() as u64!=m.len(){return Err("Evidence file size changed".into());}
    Ok(bytes)
}
fn export_dir(root:&Path,preset:&Preset)->Result<Option<PathBuf>,String>{
    preset.validate()?;
    if !dir(root)? {return Err("Missing project root".into())}
    let mut p=root.to_path_buf();
    for part in ["build","exports",preset.id.as_str()]{
        p.push(part);
        if !dir(&p)? {return Ok(None)}
    }
    Ok(Some(p))
}
fn saved_profile(root:&Path)->Result<(Vec<u8>,ProjectProfile),String>{
    if !dir(&root.join("settings"))?{return Err("No saved project settings".into())}
    let bytes=file(&root.join("settings/project.json"),1024*1024)?;
    let v:ProjectProfile=serde_json::from_slice(&bytes).map_err(|e|format!("Invalid saved project settings: {e}"))?;
    v.export_presets.validate()?;
    v.runtime_systems.validate()?;
    v.audio_mixer.validate()?;
    Ok((bytes,v))
}
fn settings_match(a:&ProjectProfile,b:&ProjectProfile)->Result<bool,String>{
    // Snapshot fields the GD15 writer actually uses; never compare local user rebinds.
    let fields=|p:&ProjectProfile|serde_json::to_vec(&(&p.export_presets,&p.runtime_systems,&p.audio_mixer,
        (p.design_width,p.design_height))).map_err(|e|e.to_string());
    Ok(fields(a)?==fields(b)?)
}
fn checked_path(root:&Path,relative:&str)->Result<PathBuf,String>{
    if !path_ok(relative){return Err("Nonportable artifact path".into())}
    let parts:Vec<_>=relative.split('/').collect();
    let mut path=root.to_owned();
    for (i,part) in parts.iter().enumerate(){
        path.push(part);
        if i+1<parts.len()&&!dir(&path)?{return Err("Missing artifact directory".into());}
    }
    Ok(path)
}
fn inventory(root:&Path,expected:&BTreeSet<String>,control:&BuildControl)->Result<(),String>{
    let mut prefixes=BTreeSet::new();
    for p in expected{
        for (i,_) in p.match_indices('/') {prefixes.insert(p[..i].to_owned());}
    }
    let mut stack=vec![(root.to_path_buf(),String::new())];
    let mut seen=BTreeSet::new();let mut count=0;
    while let Some((d,prefix))=stack.pop(){
        control.checkpoint()?;
        if !dir(&d)?{return Err("Export directory changed".into());}
        for e in fs::read_dir(d).map_err(|e|e.to_string())?{
            control.checkpoint()?;count+=1;if count>16_384{return Err("Export inventory exceeds entry budget".into())}
            let e=e.map_err(|e|e.to_string())?;
            let name=e.file_name().into_string().map_err(|_|"Non-UTF-8 export entry")?;
            let rel=format!("{prefix}{name}");
            if !path_ok(&rel){return Err("Nonportable export inventory".into());}
            let meta=fs::symlink_metadata(e.path()).map_err(|e|e.to_string())?;
            if !plain_asset(&meta){return Err("Linked/reparse export entry".into())}
            if meta.is_dir(){
                if !prefixes.contains(&rel){return Err(format!("Unexpected export directory: {rel}"));}
                stack.push((e.path(),format!("{rel}/")));
            }else if !meta.is_file()||!expected.contains(&rel)||!seen.insert(rel.clone()){
                return Err(format!("Unexpected export entry: {rel}"));
            }
        }
    }
    if &seen!=expected{return Err("Export inventory missing declared files".into())}
    Ok(())
}
pub(super) fn receipt(root:&Path,expected_sha:Option<&str>,control:&BuildControl)->Result<(String,Receipt),String>{
    let raw=file(&root.join(RECEIPT),MAX_RECEIPT)?;
    let sha=digest(&raw);
    if let Some(expected)=expected_sha{if !hash_ok(expected)||expected!=sha{return Err("Receipt changed since this session's publication".into())}}
    let r:Receipt=serde_json::from_slice(&raw).map_err(|e|format!("Invalid export receipt: {e}"))?;
    r.preset.validate()?;
    if r.version!=1||r.target!="webgl2"||r.files.len()>8192||!hash_ok(&r.source_sha256)||!hash_ok(&r.settings_sha256){
        return Err("Invalid v1 WebGL2 receipt".into());
    }
    let mut total=0_u64;
    let mut seen=BTreeSet::from([RECEIPT.to_owned()]);
    let mut previous="";
    for f in &r.files{
        if !path_ok(&f.path)||f.path.as_str()<=previous||!seen.insert(f.path.clone())||f.bytes>MAX_FILE||!hash_ok(&f.sha256){
            return Err("Invalid, duplicate or unsorted receipt record".into())
        }
        previous=&f.path;
        total=total.checked_add(f.bytes).filter(|v|*v<=MAX_TOTAL).ok_or("Export total byte budget exceeded")?;
    }
    if r.total_bytes!=total{return Err("Receipt total byte count mismatch".into())}
    for required in ["index.html","scene.json","config.json","game-entry.mjs","engine/cc.js","resource-manifest.json","export-server.mjs","run-web.cmd"]{
        if !seen.contains(required){return Err(format!("Missing required artifact {required}"))}
    }
    if let Some(intent)=&r.feature_profile{
        intent.validate()?;
        if !["fc3-receipt.json","types/cc.d.ts","types/engine-types.json","types/unpack.mjs"].iter().all(|p|seen.contains(*p)){return Err("Incomplete FC3 physical receipt inventory".into())}
        let raw=file(&checked_path(root,"fc3-receipt.json")?,1024*1024)?;
        let physical:serde_json::Value=serde_json::from_slice(&raw).map_err(|_|"Invalid FC3 physical receipt")?;
        if physical["status"]!="compiled-selected-webgl2"||physical["cacheKey"]!=intent.cache_key||physical["profileId"]!=intent.profile_id{return Err("FC3 physical receipt identity mismatch".into())}
        if !seen.contains("fc4-plan.json"){return Err("FC4 resource receipt missing; rebuild clipped preset".into())}
        let plan=file(&checked_path(root,"fc4-plan.json")?,4*1024*1024)?;
        let manifest:Vec<ResourceRecord>=serde_json::from_slice(&file(&checked_path(root,"resource-manifest.json")?,4*1024*1024)?).map_err(|_|"Invalid FC4 alias manifest")?;
        resources::verify_inventory(std::str::from_utf8(&plan).map_err(|_|"Invalid FC4 receipt UTF-8")?,&manifest,&r.files,&intent.profile_id,&intent.cache_key,&r.scene_url)?;
        if !seen.contains("fc5-installed.json"){return Err("FC5 installed manifest missing; rebuild clipped preset".into())}
        let installed_raw=file(&checked_path(root,"fc5-installed.json")?,4*1024*1024)?;
        let actual:serde_json::Value=serde_json::from_slice(&installed_raw).map_err(|_|"Invalid FC5 installed metadata")?;
        let p=resources::parse(std::str::from_utf8(&plan).map_err(|_|"FC5 invalid plan")?)?;
        let expected=installed::make(&physical,&p,&r.files,&digest(&file(&checked_path(root,"resource-manifest.json")?,4*1024*1024)?),&digest(&plan),&intent.profile_id,&intent.cache_key)?;
        let cfg:serde_json::Value=serde_json::from_slice(&file(&checked_path(root,"config.json")?,4096)?).map_err(|_|"Invalid FC5 config")?;
        if actual!=expected||(if actual["enabled"]==true{cfg["fc5InstalledSha256"]!=digest(&installed_raw)}else{cfg.get("fc5InstalledSha256").is_some()}){return Err("FC5 installed ABI/config pin mismatch".into())}
    }else if seen.contains("fc3-receipt.json")||seen.contains("fc4-plan.json")||seen.contains("fc5-installed.json"){return Err("Unexpected FC3 artifact in independent export".into())}
    inventory(root,&seen,control)?;
    for f in &r.files{
        control.checkpoint()?;
        if file_hash(&checked_path(root,&f.path)?,f.bytes,control)?!=(f.bytes,f.sha256.clone()){
            return Err(format!("Artifact receipt mismatch: {}",f.path))
        }
    }
    if file(&checked_path(root,"export-server.mjs")?,128*1024)?!=SERVER.as_bytes()
        ||file(&checked_path(root,"run-web.cmd")?,4096)?!=LAUNCH.as_bytes(){
        return Err("Launcher bytes differ from this Editor's trusted templates".into());
    }
    inventory(root,&seen,control)?;
    if file(&root.join(RECEIPT),MAX_RECEIPT)?!=raw {return Err("Receipt changed during scan".into());}
    Ok((sha,r))
}
struct Inputs {
    profile:ProjectProfile,bundles:BundleConfig,source:String,assets:Vec<crate::domain::asset::AssetInfo>,bundle_report:asset_bundles::BundleReport,
}
fn inspect_one(request:&Request,preset:&Preset,inputs:&Inputs,control:&BuildControl)->ExportEvidence{
    let result=(||{
        let Some(output)=export_dir(&request.root,preset)? else{return Ok(ExportEvidence::new(preset.clone(),State::Missing,"No published output. Build this preset explicitly."))};
        if !output.join(RECEIPT).try_exists().map_err(|e|e.to_string())?{
            return Ok(ExportEvidence::new(preset.clone(),State::Missing,"Published directory has no receipt; retain existing files and inspect output."));
        }
        let expected=request.expected.get(&preset.id).map(String::as_str);
        let (sha,r)=receipt(&output,expected,control)?;
        let wanted=inputs.assets.iter().filter(|a|a.uuid==preset.scene_uuid).collect::<Vec<_>>();
        let valid_scene=wanted.len()==1&&wanted[0].asset_type=="scene"&&!wanted[0].is_dir&&!wanted[0].editor_only&&wanted[0].url==r.scene_url;
        let settings=settings_fingerprint(preset,&inputs.profile.runtime_systems,&inputs.profile.audio_mixer,
            (inputs.profile.design_width,inputs.profile.design_height),&inputs.bundles)?;
        let mut row=ExportEvidence::new(preset.clone(),State::Consistent,
            "All files and declared inputs match. Unsigned receipt has no independent trusted session digest; no runtime executed.");
        row.receipt_sha256=Some(sha);row.source_sha256=Some(r.source_sha256.clone());row.settings_sha256=Some(r.settings_sha256.clone());row.bytes=Some(r.total_bytes);row.files=Some(r.files.len());
        if !valid_scene||r.preset!=*preset||r.source_sha256!=inputs.source||r.settings_sha256!=settings{
            row.state=State::Stale;row.detail="Artifact bytes match their receipt, but scene identity, saved preset, project assets or export settings changed.".into();
        }else if let Err(e)=(FsSceneRepository{paths:ProjectPaths{root:request.root.clone()}}).load_versioned(&r.scene_url){
            row.state=State::Invalid;row.detail=format!("Saved scene cannot be loaded: {e}");
        }else if let Err(e)=if r.feature_profile.is_some(){resources::selected_packs(&inputs.bundle_report,&preset.bundles).map(|_|())}else{plan_packs(&inputs.bundle_report,&preset.bundles).map(|_|())}{
            row.state=State::Invalid;row.detail=format!("Current resource closure blocked: {e}");
        }else if let Some(intent)=&r.feature_profile{
            match crate::infrastructure::feature_profiles::verify_build_intent(&request.root,intent,preset.mode,control){
                Ok(snapshot)=>{
                    let selected=if preset.size.full_baseline{inputs.bundle_report.bundles.iter().map(|b|b.id.clone()).collect()}else{preset.bundles.clone()};
                    let packs=resources::selected_packs(&inputs.bundle_report,&selected)?;
                    let plan=resources::evaluate(&request.root,&snapshot,&inputs.bundle_report,&r.scene_url,&packs,control)?;
                    if file(&checked_path(&output,"fc4-plan.json")?,4*1024*1024)?!=plan.raw.as_bytes(){row.state=State::Stale;row.detail="FC4 resource closure differs from current snapshot.".into();}
                    else{if expected.is_some(){row.state=State::SessionMatched;}row.detail="FC3 compiler and FC4 physical resource snapshot, saved input and sealed inventory match; device qualification separate.".into();}
                }
                Err(e)=>{row.state=State::Stale;row.detail=format!("FC3 snapshot cannot be reverified: {e}");}
            }
        }else if expected.is_some(){
            row.state=State::SessionMatched;row.detail="Exact session publication digest, declared inputs and sealed inventory match. Runtime/device and Engine provenance remain unqualified.".into();
        }
        Ok(row)
    })();
    result.unwrap_or_else(|e:String|ExportEvidence::new(preset.clone(),State::Invalid,e))
}
pub(crate) fn inspect_exports(request:Request,control:&BuildControl)->Result<Evidence,String>{
    control.checkpoint()?;
    let presets=&request.profile.export_presets.presets;
    request.profile.export_presets.validate()?;
    if presets.is_empty(){return Ok(Evidence{exports:vec![],input_problem:None})}
    let blocked=|message:String|Evidence{exports:presets.iter().map(|p|ExportEvidence::new(p.clone(),State::Invalid,&message)).collect(),input_problem:Some(message)};
    if !dir(&request.root)?{return Ok(blocked("Project root missing".into()))}
    let read_inputs=(||{
        let (raw,profile)=saved_profile(&request.root)?;
        if !settings_match(&profile,&request.profile)?{return Err("Saved export settings differ from current Editor settings; reload before auditing".into())}
        let bundles=BundleStore::new(request.root.clone()).load()?.config;
        let repo=FsAssetRepository{paths:ProjectPaths{root:request.root.clone()},types:request.asset_types.clone(),max_entries:20_000};
        let identities=asset_identity::Index::load(&request.root)?;
        let assets=repo.scan()?;
        let source=source_fingerprint(&repo,&assets,control)?;
        let bundle_report=asset_bundles::build_report(&repo,&bundles)?;
        Ok::<_,String>((raw,Inputs{profile,bundles,source,assets,bundle_report},repo,identities))
    })();
    let (raw,inputs,repo,identities)=match read_inputs{Ok(v)=>v,Err(e)=>{control.checkpoint()?;return Ok(blocked(e))}};
    let mut exports=Vec::new();
    for preset in presets{
        control.checkpoint()?;
        exports.push(inspect_one(&request,preset,&inputs,control));
    }
    // Recheck source/settings after hashing output. This is a point-in-time
    // comparison, not a CAS lock or a signed provenance claim.
    control.checkpoint()?;
    let still_current=(||{
        if saved_profile(&request.root)?.0!=raw||BundleStore::new(request.root.clone()).load()?.config!=inputs.bundles
            ||source_fingerprint(&repo,&repo.scan()?,control)?!=inputs.source{return Err("Project inputs changed during readiness scan".into())}
        identities.verify_current()
    })();
    if let Err(e)=still_current{control.checkpoint()?;return Ok(blocked(e));}
    Ok(Evidence{exports,input_problem:None})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{application::{build::BuildMode,export_presets::{Catalog,Target}},domain::asset::{AssetTypeDecl,AssetTypeTable,uuid_for_url}};
    struct Fixture{_root:crate::extension::sdk::TestRoot,request:Request,out:PathBuf,receipt_sha:String}
    impl Fixture {
        fn make()->Self {
            let root=crate::extension::sdk::TestRoot::create().unwrap();
            fs::create_dir_all(root.0.join("assets")).unwrap();
            fs::create_dir_all(root.0.join("settings")).unwrap();
            let url="db://assets/level.scene";fs::write(root.0.join("assets/level.scene"),serde_json::to_vec(&crate::domain::Scene::new("level")).unwrap()).unwrap();
            let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"scene".into(),label:"Scene".into(),extensions:vec!["scene".into()],icon:String::new(),color:None}]};
            let preset=Preset{id:"release".into(),scene_uuid:uuid_for_url(url),target:Target::Webgl2,mode:BuildMode::Release,bundles:BTreeSet::new(),size:Default::default()};
            let mut profile=ProjectProfile::default();profile.export_presets=Catalog{version:1,presets:vec![preset.clone()]};
            fs::write(root.0.join("settings/project.json"),serde_json::to_vec(&profile).unwrap()).unwrap();
            let repo=FsAssetRepository{paths:ProjectPaths{root:root.0.clone()},types:types.clone(),max_entries:100};
            let source_sha256=source_fingerprint(&repo,&repo.scan().unwrap(),&BuildControl::default()).unwrap();
            let settings_sha256=settings_fingerprint(&preset,&profile.runtime_systems,&profile.audio_mixer,
                (profile.design_width,profile.design_height),&BundleConfig::default()).unwrap();
            let out=root.0.join("build/exports/release");
            fs::create_dir_all(&out).unwrap();
            let mut files=Vec::new();let mut total=0;
            for (p,b) in [("index.html",b"test".as_slice()),("scene.json",b"{}"),("config.json",b"{}"),("game-entry.mjs",b"//not executed"),
                ("engine/cc.js",b"//not executed"),("resource-manifest.json",b"[]"),("export-server.mjs",SERVER.as_bytes()),("run-web.cmd",LAUNCH.as_bytes())]{
                super::super::put(&out,&mut files,p,b,&mut total).unwrap();
            }
            files.sort_by(|a,b|a.path.cmp(&b.path));
            let r=Receipt{version:1,target:"webgl2".into(),feature_profile:None,preset:preset.clone(),scene_url:url.into(),source_sha256,settings_sha256,files,total_bytes:total};
            let raw=serde_json::to_vec(&r).unwrap();
            fs::write(out.join(RECEIPT),&raw).unwrap();
            Self{request:Request{root:root.0.clone(),asset_types:types,profile,expected:Default::default()},out,_root:root,receipt_sha:digest(&raw)}
        }
        fn request(&self)->Request {
            Request{root:self.request.root.clone(),asset_types:self.request.asset_types.clone(),profile:self.request.profile.clone(),expected:self.request.expected.clone()}
        }
        fn inspect(&self)->ExportEvidence{inspect_exports(self.request(),&BuildControl::default()).unwrap().exports.remove(0)}
        fn rewrite(&self,f:impl FnOnce(&mut Receipt)){
            let mut r:Receipt=serde_json::from_slice(&fs::read(self.out.join(RECEIPT)).unwrap()).unwrap();f(&mut r);
            fs::write(self.out.join(RECEIPT),serde_json::to_vec(&r).unwrap()).unwrap();
        }
    }
    #[test]
    fn gd19_settings_digest_preserves_gd15_v1_byte_contract(){
        let f=Fixture::make();let profile=&f.request.profile;let preset=&profile.export_presets.presets[0];
        let bundles=BundleConfig::default();let design=(profile.design_width,profile.design_height);
        let old=digest(&serde_json::to_vec(&(preset,&profile.runtime_systems,&profile.audio_mixer,design,&bundles)).unwrap());
        assert_eq!(settings_fingerprint(preset,&profile.runtime_systems,&profile.audio_mixer,design,&bundles).unwrap(),old);
        let raw=fs::read(f.out.join(RECEIPT)).unwrap();let receipt:Receipt=serde_json::from_slice(&raw).unwrap();
        assert_eq!(serde_json::to_vec(&receipt).unwrap(),raw);
    }
    #[test]
    fn gd19_consistency_session_anchor_staleness_and_no_writes(){
        let mut f=Fixture::make();
        let before=fs::read(f.out.join(RECEIPT)).unwrap();
        let raw_settings=fs::read(f.request.root.join("settings/project.json")).unwrap();
        let src=fs::read(f.request.root.join("assets/level.scene")).unwrap();
        assert_eq!(f.inspect().state,State::Consistent);
        assert_eq!(serde_json::to_vec(&f.inspect()).unwrap(),serde_json::to_vec(&f.inspect()).unwrap());
        f.request.expected.insert("release".into(),f.receipt_sha.clone());
        assert_eq!(f.inspect().state,State::SessionMatched);
        assert_eq!(fs::read(f.out.join(RECEIPT)).unwrap(),before);
        assert_eq!(fs::read(f.request.root.join("settings/project.json")).unwrap(),raw_settings);
        assert_eq!(fs::read(f.request.root.join("assets/level.scene")).unwrap(),src);
        fs::write(f.request.root.join("assets/level.scene"),b"{ }").unwrap();
        assert_eq!(f.inspect().state,State::Stale);
        fs::write(f.request.root.join("assets/level.scene"),src).unwrap();
        let mut p=f.request.profile.clone();p.design_width+=1.;fs::write(f.request.root.join("settings/project.json"),serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(f.inspect().state,State::Invalid); // profile not reloaded
        f.request.profile=p;assert_eq!(f.inspect().state,State::Stale);
    }
    #[test]
    fn gd19_rejects_tampered_receipt_routes_inventory_and_launcher(){
        let f=Fixture::make();
        fs::write(f.out.join("engine/cc.js"),b"//tampered").unwrap();assert_eq!(f.inspect().state,State::Invalid);
        let f=Fixture::make();fs::write(f.out.join("unknown.txt"),b"extra").unwrap();assert_eq!(f.inspect().state,State::Invalid);
        let f=Fixture::make();f.rewrite(|r|r.files[0].path="../outside".into());assert_eq!(f.inspect().state,State::Invalid);
        let f=Fixture::make();f.rewrite(|r|r.files[0].path="aux.txt".into());assert_eq!(f.inspect().state,State::Invalid);
        let f=Fixture::make();let p=f.out.join("run-web.cmd");let changed=b"@echo altered";fs::write(p,changed).unwrap();
        f.rewrite(|r|{let s=r.files.iter_mut().find(|v|v.path=="run-web.cmd").unwrap();r.total_bytes=r.total_bytes-s.bytes+changed.len() as u64;s.bytes=changed.len() as u64;s.sha256=digest(changed);});
        assert_eq!(f.inspect().state,State::Invalid);
        let mut f=Fixture::make();f.request.expected.insert("release".into(),"1".repeat(64));assert_eq!(f.inspect().state,State::Invalid);
    }
    #[test]
    fn gd19_missing_and_cancelled_never_create_output(){
        let f=Fixture::make();fs::remove_dir_all(f.out.parent().unwrap()).unwrap();
        assert_eq!(f.inspect().state,State::Missing);
        assert!(!f.out.parent().unwrap().exists());
        let c=BuildControl::default();c.cancel();assert!(inspect_exports(f.request(),&c).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn gd19_refuses_linked_export_parent(){
        let f=Fixture::make();let parent=f.out.parent().unwrap();let target=f.request.root.join("alternative");
        fs::rename(parent,&target).unwrap();std::os::unix::fs::symlink(target,parent).unwrap();
        assert_eq!(f.inspect().state,State::Invalid);
    }
}
