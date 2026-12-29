//! Explicit bundle metadata store; keep independent of project profile and
//! runtime packaging. Never create a file when simply inspecting a project.
use std::{fs,path::{Path,PathBuf}};
use crate::application::{asset_bundles::BundleConfig,ports::AssetRepository};
use super::{asset_identity::plain_asset,atomic_scene_file};
const LIMIT:usize=128*1024;
#[derive(Clone,Debug)]
pub struct BundleDocument{pub config:BundleConfig,raw:Option<Vec<u8>>}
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
        let config=match &raw{Some(bytes)=>serde_json::from_slice(bytes).map_err(|e|format!("Invalid bundle config: {e}"))?,None=>BundleConfig::default()};
        Ok(BundleDocument{config,raw})
    }
    pub fn save(&self,original:&BundleDocument,draft:&BundleConfig,repo:&dyn AssetRepository)->Result<BundleDocument,String>{
        draft.validate(repo)?;
        let bytes=serde_json::to_vec_pretty(draft).map_err(|e|e.to_string())?;
        if bytes.len()>LIMIT{return Err("Bundle config exceeds 128 KiB".into())}
        let path=self.path()?;
        atomic_scene_file::publish(&path,&bytes,original.raw.is_none(),||{
            if self.path()?!=path||atomic_scene_file::read_bounded(&path,LIMIT)?!=original.raw{return Err("Bundle config changed externally; reload before saving".into())}
            draft.validate(repo)
        })?;
        Ok(BundleDocument{config:draft.clone(),raw:Some(bytes)})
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
