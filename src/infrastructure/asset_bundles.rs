//! Explicit bundle metadata store; keep independent of project profile and
//! runtime packaging. Never create a file when simply inspecting a project.
use std::{fs,path::{Path,PathBuf}};
use crate::{application::{asset_bundles::{BundleConfig,BundleDefinition,build_report},ports::AssetRepository,addressables},domain::content_addressables::planner::Settings};
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
use super::{asset_identity::plain_asset,atomic_scene_file};
const LIMIT:usize=128*1024;
#[derive(Clone,Debug)]
pub struct BundleDocument{pub config:BundleConfig,pub addressables:Option<Settings>,raw:Option<Vec<u8>>}
impl BundleDocument{
    pub fn revision(&self)->Option<String>{self.raw.as_ref().map(|bytes|format!("{:x}",Sha256::digest(bytes)))}
}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct V2{version:u32,main_dependencies:Vec<String>,bundles:Vec<BundleDefinition>,addressables:Settings}
impl V2{
    fn new(cfg:&BundleConfig,meta:&Settings)->Self{Self{version:2,main_dependencies:cfg.main_dependencies.clone(),bundles:cfg.bundles.clone(),addressables:meta.clone()}}
}
pub struct BundleStore{root:PathBuf}
fn check(path:&Path,dir:bool)->Result<(),String>{
    match fs::symlink_metadata(path){
        Ok(m) if plain_asset(&m)&&(if dir{m.is_dir()}else{m.is_file()})=>Ok(()),
        Ok(_)=>Err("Bundle settings must be plain project directories/files".into()),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),
        Err(e)=>Err(e.to_string())
    }
}
impl BundleStore{
    pub fn new(root:PathBuf)->Self{Self{root}}
    fn path(&self)->Result<PathBuf,String>{
        let dir=self.root.join("settings");check(&dir,true)?;
        let file=dir.join("asset-bundles.json");check(&file,false)?;Ok(file)
    }
    pub fn load(&self)->Result<BundleDocument,String>{
        let raw=atomic_scene_file::read_bounded(&self.path()?,LIMIT)?;
        let (config,meta)=match &raw{
            Some(bytes)=>{
                let value:serde_json::Value=serde_json::from_slice(bytes).map_err(|e|format!("Invalid bundle config: {e}"))?;
                match value["version"].as_u64(){
                    Some(1)=>(serde_json::from_slice(bytes).map_err(|e|format!("Invalid v1 bundle config: {e}"))?,None),
                    Some(2)=>{
                        let d:V2=serde_json::from_slice(bytes).map_err(|e|format!("Invalid v2 bundle config: {e}"))?;
                        let cfg=BundleConfig{version:1,main_dependencies:d.main_dependencies,bundles:d.bundles};
                        d.addressables.validate(&addressables::names(&cfg))?;(cfg,Some(d.addressables))
                    }
                    _=>return Err("Unknown bundle settings version".into())
                }
            }
            None=>(BundleConfig::default(),None),
        };
        Ok(BundleDocument{config,addressables:meta,raw})
    }
    pub fn save(&self,original:&BundleDocument,draft:&BundleConfig,repo:&dyn AssetRepository)->Result<BundleDocument,String>{
        if let Some(meta)=&original.addressables{return self.save_addressables(original,draft,meta,repo)}
        draft.validate(repo)?;
        let bytes=serde_json::to_vec_pretty(draft).map_err(|e|e.to_string())?;
        self.publish(original,draft,None,bytes,repo)
    }
    /// Explicit v1->v2 migration backed up by exact bytes before publishing.
    /// Existing v1 readers via load/config keep receiving the same v1 projection.
    pub fn save_addressables(&self,original:&BundleDocument,draft:&BundleConfig,meta:&Settings,repo:&dyn AssetRepository)->Result<BundleDocument,String>{
        draft.validate(repo)?;if !meta.entries.is_empty()&&!repo.identity_migrated(){return Err("AB1 register stable Asset UUIDs before saving addresses".into())}addressables::validate_settings(draft,meta,&build_report(repo,draft)?)?;
        let path=self.path()?;
        if atomic_scene_file::read_bounded(&path,LIMIT)?!=original.raw{return Err("Bundle config changed externally; reload before saving".into())}
        if original.addressables.is_none(){
            if let Some(old)=&original.raw{
                let name=format!("asset-bundles.v1.{:x}.bak",Sha256::digest(old));
                let backup=path.with_file_name(name);check(&backup,false)?;
                match atomic_scene_file::read_bounded(&backup,LIMIT)?{
                    Some(bytes) if bytes!=*old=>return Err("AB1 migration backup collision; retain both".into()),
                    Some(_)=>(),
                    None=>atomic_scene_file::publish(&backup,old,true,||{
                        if self.path()?!=path||atomic_scene_file::read_bounded(&path,LIMIT)?!=original.raw{return Err("AB1 migration input changed".into())}Ok(())
                    })?
                }
            }
        }
        let bytes=serde_json::to_vec_pretty(&V2::new(draft,meta)).map_err(|e|e.to_string())?;
        self.publish(original,draft,Some(meta),bytes,repo)
    }
    fn publish(&self,original:&BundleDocument,draft:&BundleConfig,meta:Option<&Settings>,bytes:Vec<u8>,repo:&dyn AssetRepository)->Result<BundleDocument,String>{
        if bytes.len()>LIMIT{return Err("Bundle config exceeds 128 KiB".into())}
        let path=self.path()?;
        atomic_scene_file::publish(&path,&bytes,original.raw.is_none(),||{
            if self.path()?!=path||atomic_scene_file::read_bounded(&path,LIMIT)?!=original.raw{return Err("Bundle config changed externally; reload before saving".into())}
            draft.validate(repo)?;
            if let Some(meta)=meta{addressables::validate_settings(draft,meta,&build_report(repo,draft)?)?;}
            Ok(())
        })?;
        Ok(BundleDocument{config:draft.clone(),addressables:meta.cloned(),raw:Some(bytes)})
    }
}

/// Explicit new-file export; never create inside the source Asset database
/// (which would require registering a new asset) and never overwrite.
pub fn export_report(root:&Path,destination:&Path,report:&crate::application::asset_bundles::BundleReport)->Result<(),String>{
    if !destination.is_absolute()||!destination.extension().and_then(|e|e.to_str()).is_some_and(|e|e.eq_ignore_ascii_case("json")){
        return Err("Choose a new absolute .json report path".into())
    }
    let parent=destination.parent().ok_or("Missing report destination parent")?.canonicalize().map_err(|e|e.to_string())?;
    let assets=root.join("assets").canonicalize().map_err(|e|e.to_string())?;
    if parent.starts_with(assets){return Err("Export outside the project assets directory".into())}
    let target=parent.join(destination.file_name().ok_or("Missing report filename")?);
    let json=report.json()?;
    if json.len()>16*1024*1024{return Err("Dependency report exceeds 16 MiB".into())}
    atomic_scene_file::publish(&target,json.as_bytes(),true,||Ok(()))
}
