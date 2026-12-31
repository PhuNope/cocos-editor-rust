//! Reviewed packages are user-local and project-scoped; no project authority.
use std::{fs,path::{Path,PathBuf}};
use sha2::{Digest,Sha256};
use crate::extension::sdk::{Catalog,Package,MAX_MANIFEST};
use super::{atomic_scene_file,asset_identity::plain_asset};
const LIMIT:usize=3*1024*1024;
#[derive(Clone)]
pub(crate) struct Document{pub catalog:Catalog,raw:Option<Vec<u8>>}
pub(crate) struct Store{path:PathBuf}
fn check(path:&Path,dir:bool)->Result<(),String>{
    match fs::symlink_metadata(path){
        Ok(m) if plain_asset(&m)&&(if dir{m.is_dir()}else{m.is_file()})=>Ok(()),
        Ok(_)=>Err("Plugin catalog requires plain user-local paths".into()),
        Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),
        Err(e)=>Err(e.to_string())
    }
}
impl Store{
    pub fn for_project(user_dir:&Path,root:&Path)->Self{
        let path=root.canonicalize().unwrap_or_else(|_|root.to_path_buf());
        let id=format!("{:x}",Sha256::digest(path.to_string_lossy().as_bytes()));
        Self{path:user_dir.join("editor-plugins-v1").join(format!("{id}.json"))}
    }
    fn check(&self)->Result<(),String>{
        let dir=self.path.parent().ok_or("Missing plugin catalog directory")?;
        check(dir.parent().ok_or("Missing user directory")?,true)?;check(dir,true)?;check(&self.path,false)
    }
    pub fn load(&self)->Result<Document,String>{
        self.check()?;let raw=atomic_scene_file::read_bounded(&self.path,LIMIT)?;
        let catalog=match &raw{Some(b)=>serde_json::from_slice::<Catalog>(b).map_err(|e|format!("Plugin catalog: {e}"))?,None=>Catalog::default()};
        catalog.validate()?;Ok(Document{catalog,raw})
    }
    pub fn save(&self,old:&Document,next:Catalog)->Result<Document,String>{
        next.validate()?;self.check()?;
        let bytes=serde_json::to_vec(&next).map_err(|e|e.to_string())?;
        if bytes.len()>LIMIT{return Err("Plugin catalog exceeds 3 MiB".into())}
        atomic_scene_file::publish(&self.path,&bytes,old.raw.is_none(),||{
            self.check()?;
            if atomic_scene_file::read_bounded(&self.path,LIMIT)?!=old.raw{return Err("Plugin catalog changed externally; restart Editor before modifying".into())}Ok(())
        })?;
        Ok(Document{catalog:next,raw:Some(bytes)})
    }
}
pub(crate) fn review_file(path:&Path)->Result<Package,String>{
    if !path.is_absolute()||!path.extension().and_then(|e|e.to_str()).is_some_and(|e|e.eq_ignore_ascii_case("json")){return Err("Choose an absolute SDK manifest .json path".into())}
    check(path,false)?;
    let raw=atomic_scene_file::read_bounded(path,MAX_MANIFEST)?.ok_or("Plugin manifest not found")?;
    Package::review(String::from_utf8(raw).map_err(|_|"SDK manifest must be UTF-8")?)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn catalog_is_project_scoped_and_rejects_stale_writer(){
        let root=crate::infrastructure::host_process::RunDirectory::create().unwrap();
        let user=root.0.join("user");let project=root.0.join("project");fs::create_dir(&project).unwrap();
        let s=Store::for_project(&user,&project);
        let first=s.load().unwrap();let stale=s.load().unwrap();
        let mut next=first.catalog.clone();
        let p=Package::review(include_str!("../../extensions/sdk-example/package.json").into()).unwrap();
        next.packages.insert(p.manifest().unwrap().name,p);
        s.save(&first,next).unwrap();
        assert!(s.save(&stale,Catalog::default()).is_err());
        assert!(Store::for_project(&user,&root.0.join("other")).load().unwrap().catalog.packages.is_empty());
        assert_eq!(s.load().unwrap().catalog.packages.len(),1);
    }
}
