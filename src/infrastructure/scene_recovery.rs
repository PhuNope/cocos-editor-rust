//! Recovery storage under the user configuration folder, partitioned by the
//! canonical project path. Originals under assets are never modified here.
use std::{fs,path::{Path,PathBuf}};
use crate::application::scene_recovery::{SceneRecoveryStore,RecoveryRecord,RecoveryListing,
    valid_key,MAX_RECOVERY_RECORDS,MAX_RECOVERY_BYTES};
use super::atomic_scene_file::{publish,read_bounded};

pub struct FsSceneRecoveryStore{pub directory:PathBuf}
impl FsSceneRecoveryStore{
    pub fn for_project(user_dir:&Path,project:&Path)->Self{
        use sha2::{Digest,Sha256};
        let canonical=project.canonicalize().unwrap_or_else(|_|project.to_owned());
        let key=Sha256::digest(canonical.to_string_lossy().as_bytes());
        Self{directory:user_dir.join("scene-recovery").join(format!("{key:x}"))}
    }
    fn path(&self,key:&str)->Result<PathBuf,String>{
        if !valid_key(key){return Err("Invalid recovery key".into())}
        Ok(self.directory.join(format!("{key}.json")))
    }
    fn keys(&self)->Result<Vec<String>,String>{
        let entries=match fs::read_dir(&self.directory){
            Ok(v)=>v,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(vec![]),Err(e)=>return Err(e.to_string())
        };
        let mut keys=Vec::new();
        for item in entries{
            let item=item.map_err(|e|e.to_string())?;
            let name=item.file_name().to_string_lossy().into_owned();
            if let Some(key)=name.strip_suffix(".json").filter(|k|valid_key(k)){
                keys.push(key.to_owned());
                if keys.len()>MAX_RECOVERY_RECORDS*2{return Err("Recovery folder exceeds safe inventory limit; review its local files".into())}
            }
        }
        keys.sort();Ok(keys)
    }
}
impl SceneRecoveryStore for FsSceneRecoveryStore{
    fn save(&self,record:&RecoveryRecord)->Result<(),String>{
        record.validate(&record.key)?;
        let path=self.path(&record.key)?;
        let exists=match fs::symlink_metadata(&path){
            Ok(m) if m.file_type().is_file()=>true,
            Ok(_)=>return Err("Recovery destination is not a regular file".into()),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>false,
            Err(e)=>return Err(e.to_string()),
        };
        if !exists&&self.keys()?.len()>=MAX_RECOVERY_RECORDS{return Err("Recovery snapshot limit reached; delete reviewed snapshots".into())}
        let bytes=serde_json::to_vec(record).map_err(|e|e.to_string())?;
        if bytes.len()>MAX_RECOVERY_BYTES{return Err("Recovery snapshot exceeds 32 MiB".into())}
        publish(&path,&bytes,!exists,||Ok(()))
    }
    fn list(&self)->Result<RecoveryListing,String>{
        let mut out=RecoveryListing::default();
        let keys=self.keys()?;
        if keys.len()>MAX_RECOVERY_RECORDS {out.warnings.push("Recovery snapshot limit exceeded; review and delete unwanted records".into());}
        for key in keys{
            match self.load(&key){
                Ok(record)=>out.records.push(record.info()),
                Err(error)=>out.warnings.push(format!("{key}: {error}")),
            }
        }
        out.records.sort_by(|a,b|b.captured_ms.cmp(&a.captured_ms).then_with(||a.key.cmp(&b.key)));
        Ok(out)
    }
    fn load(&self,key:&str)->Result<RecoveryRecord,String>{
        let bytes=read_bounded(&self.path(key)?,MAX_RECOVERY_BYTES)?.ok_or("Recovery snapshot not found")?;
        let record:RecoveryRecord=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
        record.validate(key)?;Ok(record)
    }
    fn remove(&self,key:&str)->Result<(),String>{
        let path=self.path(key)?;
        match fs::symlink_metadata(&path){
            Ok(m) if !m.file_type().is_file()=>return Err("Recovery path is not a plain file".into()),
            Ok(_)=>{},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(()),Err(e)=>return Err(e.to_string()),
        }
        fs::remove_file(path).map_err(|e|e.to_string())
    }
}
