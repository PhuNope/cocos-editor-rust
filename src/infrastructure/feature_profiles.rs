//! FC2 checked project settings and trusted host adapter. Never invoke project executables.
use crate::{application::feature_profiles::FeatureProfilesHost,domain::feature_profiles::{self as model,Catalog,Profile,Profiles,ProfilesDocument,Snapshot}};
use std::{fs::{self,File},io::Read,path::{Path,PathBuf},process::{Command,Stdio},time::Duration};
use super::{asset_identity::plain_asset,atomic_scene_file,host_process::{RunDirectory,diagnostics,wait_controlled_checked}};
const LIMIT:usize=128*1024;
pub struct Host;
fn check(path:&Path,dir:bool)->Result<(),String>{
    match fs::symlink_metadata(path){
        Ok(m) if plain_asset(&m)&&(if dir{m.is_dir()}else{m.is_file()})=>Ok(()),
        Ok(_)=>Err("FC2 settings must be plain directories/files".into()),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string()),
    }
}
fn file(root:&Path)->Result<PathBuf,String>{
    let dir=root.join("settings");check(&dir,true)?;
    let p=dir.join("feature-build-profiles.json");check(&p,false)?;Ok(p)
}
fn trusted(var:&str,dir:bool)->Result<PathBuf,String>{
    let p=PathBuf::from(std::env::var_os(var).ok_or_else(||format!("Set {var} to trusted absolute host path"))?);
    if !p.is_absolute()||!(p.is_file()||dir&&p.is_dir()){return Err(format!("Invalid trusted host path: {var}"))}Ok(p)
}
fn invoke(run:&RunDirectory,node:PathBuf,tool:PathBuf,args:&[&std::ffi::OsStr],limit:usize,control:Option<&crate::application::build::BuildControl>)->Result<String,String>{
    let out=run.0.join("report.json");let err=run.0.join("stderr.txt");
    let mut child=Command::new(node).arg(&tool).args(args).current_dir(tool.parent().ok_or("FC2 tool parent missing")?).stdin(Stdio::null())
        .stdout(File::create(&out).map_err(|e|e.to_string())?).stderr(File::create(&err).map_err(|e|e.to_string())?)
        .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").spawn().map_err(|e|format!("Start FC2 trusted Engine planner: {e}"))?;
    let status=wait_controlled_checked(&mut child,control,Duration::from_secs(120),"FC2 planner",||{
        if fs::metadata(&out).map_err(|e|e.to_string())?.len()>limit as u64||fs::metadata(&err).map_err(|e|e.to_string())?.len()>1024*1024{return Err("FC2 planner output quota exceeded".into())}Ok(())
    })?;
    if !status.success(){return Err(format!("FC2 planner failed: {}",diagnostics(&err)))}
    let mut raw=String::new();File::open(out).and_then(|f|f.take(limit as u64+1).read_to_string(&mut raw)).map_err(|e|e.to_string())?;
    if raw.len()>limit{return Err("FC2 report exceeds quota".into())}Ok(raw)
}
fn catalog_raw()->Result<String,String>{
    let run=RunDirectory::create()?;
    let raw=invoke(&run,trusted("COCOS_SEMANTIC_NODE",false)?,trusted("COCOS_FEATURE_PLAN_TOOL",false)?,&[std::ffi::OsStr::new("--catalog")],model::MAX_CATALOG_BYTES,None)?;
    Catalog::parse(&raw)?;Ok(raw.trim_end_matches(['\r','\n']).into())
}
impl FeatureProfilesHost for Host{
    fn catalog(&self)->Result<Catalog,String>{Catalog::parse(&catalog_raw()?)}
    fn load(&self,root:&Path)->Result<ProfilesDocument,String>{
        let root=root.canonicalize().map_err(|e|e.to_string())?;
        if !root.join("assets").is_dir(){return Err("Project assets missing".into())}
        let raw=atomic_scene_file::read_bounded(&file(&root)?,LIMIT)?;
        let cfg=match &raw{Some(b)=>serde_json::from_slice::<Profiles>(b).map_err(|e|format!("Invalid saved feature profiles: {e}"))?,None=>Profiles::default()};
        cfg.validate(None)?;Ok(ProfilesDocument{config:cfg,revision:raw.map(model::hash)})
    }
    fn save(&self,root:&Path,original:&ProfilesDocument,draft:&Profiles,catalog:&Catalog)->Result<ProfilesDocument,String>{
        draft.validate(Some(catalog))?;
        let root=root.canonicalize().map_err(|e|e.to_string())?;
        if !root.join("assets").is_dir(){return Err("Project assets missing".into())}
        let dest=file(&root)?;
        let bytes=serde_json::to_vec_pretty(draft).map_err(|e|e.to_string())?;
        if bytes.len()>LIMIT{return Err("Feature profile settings exceed 128 KiB".into())}
        let verify=||{
            if file(&root)?!=dest||atomic_scene_file::read_bounded(&dest,LIMIT)?.map(model::hash)!=original.revision{return Err("Feature profiles changed externally; reload before saving".into())}Ok(())
        };
        verify()?;atomic_scene_file::publish(&dest,&bytes,original.revision.is_none(),verify)?;
        Ok(ProfilesDocument{config:draft.clone(),revision:Some(model::hash(bytes))})
    }
    fn evaluate(&self,root:&Path,profile:&Profile,catalog:&Catalog,expected:Option<&str>)->Result<Snapshot,String>{
        self.evaluate_controlled(root,profile,catalog,expected,None)
    }
}
impl Host{
    fn evaluate_controlled(&self,root:&Path,profile:&Profile,catalog:&Catalog,expected:Option<&str>,control:Option<&crate::application::build::BuildControl>)->Result<Snapshot,String>{
        catalog.validate_profile(profile)?;
        let root=root.canonicalize().map_err(|e|e.to_string())?;if !root.join("assets").is_dir(){return Err("Missing project assets".into())}
        let compiler=trusted("COCOS_SEMANTIC_TYPESCRIPT",true)?;
        let run=RunDirectory::create()?;let request=run.0.join("profile.json");fs::write(&request,serde_json::to_vec(profile).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        let mut args=vec![std::ffi::OsStr::new("--profile"),root.as_os_str(),compiler.as_os_str(),request.as_os_str()];
        if let Some(key)=expected{args.push(std::ffi::OsStr::new(key));}
        let raw=invoke(&run,trusted("COCOS_SEMANTIC_NODE",false)?,trusted("COCOS_FEATURE_PLAN_TOOL",false)?,&args,model::MAX_RECEIPT_BYTES,control)?;
        let result=Snapshot::parse(&raw,profile,catalog)?;
        if expected.is_some_and(|key|key!=result.receipt.cache_key){return Err("FC2 stale profile snapshot".into())}Ok(result)
    }
}
/// Recompute the saved exact snapshot against the same trusted Engine used by
/// the player compiler. No project executable or profile-supplied command.
pub(crate) fn verify_build_intent(root:&Path,intent:&model::BuildIntent,mode:crate::application::build::BuildMode,
    control:&crate::application::build::BuildControl)->Result<Snapshot,String>{
    intent.validate()?;control.checkpoint()?;
    let engine=trusted("COCOS_MANAGED_GAME_ENGINE",true)?.canonicalize().map_err(|e|e.to_string())?;
    let planner=trusted("COCOS_FEATURE_PLAN_TOOL",false)?.canonicalize().map_err(|e|e.to_string())?;
    if planner!=engine.join("scripts/feature-clipping/plan-project-cli.mjs").canonicalize().map_err(|e|e.to_string())?{
        return Err("FC3 planner and selected compiler must use the same trusted Engine checkout".into())
    }
    let node=trusted("COCOS_SEMANTIC_NODE",false)?.canonicalize().map_err(|e|e.to_string())?;
    if node!=trusted("COCOS_MANAGED_GAME_NODE",false)?.canonicalize().map_err(|e|e.to_string())?{return Err("FC3 planner and compiler must use the same trusted Node host".into())}
    let doc=Host.load(root)?;
    let p=doc.config.profiles.iter().find(|p|p.id==intent.profile_id).ok_or("FC3 saved profile removed")?;
    if p.target!="web-webgl2"||p.architecture!="browser"||p.mode!=if mode==crate::application::build::BuildMode::Release{"release"}else{"debug"}{
        return Err("FC3 preset must match saved WebGL2 profile and Debug/Release".into())
    }
    let c=Host.catalog()?;let snapshot=Host.evaluate_controlled(root,p,&c,Some(&intent.cache_key),Some(control))?;
    if snapshot.receipt.plan.is_none()||snapshot.receipt.discovery.open_findings!=0||snapshot.receipt.discovery.closure_status!="captured-closure-checked"{
        return Err("FC3 requires all FC1 findings and FC2 conflicts resolved".into())
    }
    if Host.load(root)?.revision!=doc.revision{return Err("FC3 profile settings changed during verification".into())}
    control.checkpoint()?;Ok(snapshot)
}

/// FC4 uses the same trusted paths as verify_build_intent, and a checked
/// cache key. The Engine captures and checks the exact project twice.
pub(crate) fn evaluate_resources(root:&Path,request:&serde_json::Value,key:&str,control:&crate::application::build::BuildControl)->Result<String,String>{
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    let node=trusted("COCOS_SEMANTIC_NODE",false)?.canonicalize().map_err(|e|e.to_string())?;
    let tool=trusted("COCOS_FEATURE_PLAN_TOOL",false)?.canonicalize().map_err(|e|e.to_string())?;
    let engine=trusted("COCOS_MANAGED_GAME_ENGINE",true)?.canonicalize().map_err(|e|e.to_string())?;
    if tool!=engine.join("scripts/feature-clipping/plan-project-cli.mjs").canonicalize().map_err(|e|e.to_string())?||node!=trusted("COCOS_MANAGED_GAME_NODE",false)?.canonicalize().map_err(|e|e.to_string())?{return Err("FC4 trusted planner/Engine mismatch".into())}
    let compiler=trusted("COCOS_SEMANTIC_TYPESCRIPT",true)?;
    let run=RunDirectory::create()?;let path=run.0.join("fc4-request.json");
    let bytes=serde_json::to_vec(request).map_err(|e|e.to_string())?;if bytes.len()>4*1024*1024{return Err("FC4 request quota".into())}
    fs::write(&path,bytes).map_err(|e|e.to_string())?;
    let raw=invoke(&run,node,tool,&[std::ffi::OsStr::new("--resources"),root.as_os_str(),compiler.as_os_str(),path.as_os_str(),std::ffi::OsStr::new(key)],4*1024*1024,Some(control))?;
    Ok(raw.trim_end_matches(['\r','\n']).into())
}

pub fn cli(args:&[String])->Result<String,String>{
    match args.get(1).map(String::as_str){
        Some("--feature-profile-catalog") if args.len()==2=>catalog_raw(),
        Some("--feature-profile-plan") if (4..=5).contains(&args.len())=>{
            let root=Path::new(&args[2]);let document=Host.load(root)?;
            let profile=document.config.profiles.iter().find(|p|p.id==args[3]).ok_or("Saved FC2 profile not found")?;
            let catalog=Host.catalog()?;Host.evaluate(root,profile,&catalog,args.get(4).map(String::as_str)).map(|s|s.raw)
        }
        _=>Err("Usage: --feature-profile-catalog | --feature-profile-plan <project> <saved-profile-id> [expected-cache-key]".into()),
    }
}
