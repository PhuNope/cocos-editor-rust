//! AB1 source snapshot + trusted Engine planner. Advisory only.
use crate::{application::{addressables,asset_bundles::build_report,ports::AssetRepository},domain::content_addressables::{planner::{self as model,Request,Inventory,LogicalRow,SourceRow,Edge,Issue},validate_catalog}};
use super::{asset_bundles::BundleStore,asset_identity::{plain_asset,plain_path},fs_repos::FsAssetRepository,host_process::{RunDirectory,node_entry_path,wait_controlled_checked,diagnostics},web_compilation::read_plain};
use sha2::{Digest,Sha256};
use std::{fs,path::PathBuf,process::{Command,Stdio},time::Duration};
use serde_json::Value;
const LIMIT:u64=128*1024*1024;
fn sha(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
pub fn capture(repo:&FsAssetRepository)->Result<(Option<String>,Request),String>{
    let store=BundleStore::new(repo.paths.root.clone());let d=store.load()?;
    let config=d.addressables.clone().ok_or("Save AB1 addressable metadata explicitly first")?;
    let report=build_report(repo,&d.config)?;
    addressables::validate_settings(&d.config,&config,&report)?;
    if !config.entries.is_empty()&&!repo.identity_migrated(){return Err("AB1 addressable assets require registered stable UUIDs (migrate Asset DB first)".into())}
    let mut total=0;let mut excluded_scripts=0;let mut assets=vec![];
    let mut bundles=report.bundles.iter().map(|b|{let mut deps=b.declared.clone();deps.sort();LogicalRow{id:b.id.clone(),dependencies:deps}}).collect::<Vec<_>>();bundles.sort_by(|a,b|a.id.cmp(&b.id));
    for a in &report.assets{
        if a.bundle=="editor-only"{continue}
        if addressables::is_script(a){excluded_scripts+=1;continue}
        let path=plain_path(&repo.paths,&a.url)?;
        let b=repo.read_resource_bytes(&a.url,LIMIT-total)?;
        total+=b.len() as u64;
        if total>LIMIT||assets.len()>=4096||a.bytes!=b.len() as u64||repo.identity_for_url(&a.url)?!=a.uuid{return Err("AB1 source changed or capture budget exceeded".into())}
        let digest=sha(&b);
        let mut meta_name=path.as_os_str().to_os_string();meta_name.push(".meta");let meta_path=PathBuf::from(meta_name);
        let meta=match fs::symlink_metadata(&meta_path){
            Ok(m) if plain_asset(&m)&&m.is_file()=>Some(sha(&read_plain(&meta_path,2*1024*1024)?)),
            Ok(_)=>return Err("AB1 invalid import metadata path".into()),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,
            Err(e)=>return Err(e.to_string()),
        };
        // Only raw text/JSON without import metadata gets a shared SOURCE
        // compatibility key. Otherwise isolate by exact UUID and .meta digest.
        // This is not actual imported-object equality (AB2 must recheck).
        let ext=path.extension().and_then(|x|x.to_str()).unwrap_or("").to_ascii_lowercase();
        let import_key=if matches!(a.kind.as_str(),"text"|"json")&&meta.is_none(){model::digest(&("raw-source-v1",&a.kind,&ext))?}
            else{model::digest(&("isolated-source-v1",&a.uuid,&a.kind,meta))?};
        assets.push(SourceRow{uuid:a.uuid.clone(),url:a.url.clone(),kind:a.kind.clone(),bundle:a.bundle.clone(),bytes:a.bytes,source_sha256:digest,import_key});
    }
    assets.sort_by(|a,b|a.uuid.cmp(&b.uuid));
    let mut edges=report.edges.iter().map(|e|Edge{from:e.from.clone(),to:e.to.clone()}).collect::<Vec<_>>();edges.sort_by(|a,b|(&a.from,&a.to).cmp(&(&b.from,&b.to)));edges.dedup();
    let mut issues=report.issues.iter().map(|x|Issue{kind:x.kind.clone(),owner:x.owner.clone(),detail:x.detail.clone()}).collect::<Vec<_>>();issues.sort_by(|a,b|(&a.kind,&a.owner,&a.detail).cmp(&(&b.kind,&b.owner,&b.detail)));issues.dedup();
    let inventory=Inventory{bundles,assets,edges,issues,excluded_scripts};let source_fingerprint=model::digest(&inventory)?;
    if store.load()?.revision()!=d.revision(){return Err("AB1 settings changed during capture".into())}
    let profile_id=config.selected.clone();Ok((d.revision(),Request{version:1,config,profile_id,inventory,source_fingerprint}))
}
fn trusted(var:&str,dir:bool)->Result<PathBuf,String>{
    let p=PathBuf::from(std::env::var_os(var).ok_or_else(||format!("Configure trusted {var}"))?);
    let m=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;
    if !p.is_absolute()||!plain_asset(&m)||(if dir{!m.is_dir()}else{!m.is_file()}){return Err(format!("AB1 invalid trusted {var}"))}
    p.canonicalize().map_err(|e|e.to_string())
}
pub fn plan_saved_with_request(repo:&FsAssetRepository)->Result<(Value,String),String>{
    let (revision,req)=capture(repo)?;
    let raw=model::canonical(&req)?;if raw.len()>4*1024*1024{return Err("AB1 request quota".into())}
    let run=RunDirectory::create()?;let request=run.0.join("ab1-request.json");let stdout=run.0.join("ab1-result.json");let stderr=run.0.join("stderr.txt");
    fs::write(&request,&raw).map_err(|e|e.to_string())?;
    let engine=trusted("COCOS_MANAGED_GAME_ENGINE",true)?;let node=trusted("COCOS_MANAGED_GAME_NODE",false)?;
    let tool=engine.join("scripts/content-addressables/ab1-planner.mjs").canonicalize().map_err(|e|e.to_string())?;
    if !tool.starts_with(&engine)||!fs::symlink_metadata(&tool).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("AB1 invalid trusted planner".into())}
    let mut child=Command::new(node).arg(node_entry_path(&tool)?).arg(request.canonicalize().map_err(|e|e.to_string())?).current_dir(&run.0)
        .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null()).stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|format!("AB1 planner start: {e}"))?;
    let status=wait_controlled_checked(&mut child,None,Duration::from_secs(90),"AB1 addressable planner",||{
        if fs::metadata(&stdout).map_or(0,|m|m.len())>8*1024*1024||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("AB1 planner output quota".into())}Ok(())
    })?;
    if !status.success(){return Err(format!("AB1 blocked: {}",diagnostics(&stderr)))}
    let b=read_plain(&stdout,8*1024*1024)?;let v:Value=serde_json::from_slice(&b).map_err(|e|format!("AB1 invalid/empty planner response: {e}"))?;
    let canonical=model::canonical(&v)?;
    if b.strip_suffix(b"\n")!=Some(canonical.as_slice()){return Err("AB1 noncanonical planner report".into())}
    let profile=req.config.profiles.iter().find(|p|p.id==req.profile_id).ok_or("AB1 selected profile missing")?;
    if v["version"]!=1||v["status"]!="archive-layout-advisory"||v["buildQualified"]!=false||v["profileId"]!=req.profile_id||
        v["sourceFingerprint"]!=req.source_fingerprint||v["configFingerprint"]!=model::digest(&req.config)?{
        return Err("AB1 report identity mismatch".into())
    }
    let mut body=v.clone();let fp=body.as_object_mut().and_then(|o|o.remove("fingerprint")).ok_or("AB1 report missing fingerprint")?;
    if fp!=model::digest(&body)?{return Err("AB1 report fingerprint mismatch".into())}
    let catalog=validate_catalog(&model::canonical(&v["catalog"])?)?;
    let mode=serde_json::to_value(profile.packing_mode).map_err(|e|e.to_string())?;
    if catalog.package_id!=profile.package_id||catalog.generation!=profile.generation||Value::String(catalog.packing_mode)!=mode||v["summary"]["physicalArchives"]!=catalog.archives.len(){return Err("AB1 catalog/profile mismatch".into())}
    let (current,next)=capture(repo)?;
    if current!=revision||next!=req{return Err("AB1 source/settings changed during planning; refresh".into())}
    Ok((v,String::from_utf8(raw).map_err(|e|e.to_string())?))
}
pub fn plan_saved(repo:&FsAssetRepository)->Result<Value,String>{plan_saved_with_request(repo).map(|(v,_)|v)}
