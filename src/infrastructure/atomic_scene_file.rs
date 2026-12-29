//! Same-directory staging for scene and recovery files. A complete synced
//! temporary file is published by rename (replace) or hard link (exclusive).
//! Never delete a destination to make rename succeed. Filesystem compare at
//! pre-commit is not a CAS against a non-cooperating concurrent rename.
use std::{fs,io::{Read,Write},path::{Path,PathBuf}};
use crate::application::ports::SceneRevision;

pub(crate) const MAX_SCENE_BYTES:usize=64*1024*1024;

pub(crate) fn read_bounded(path:&Path,max:usize)->Result<Option<Vec<u8>>,String>{
    match fs::symlink_metadata(path) {
        Ok(m) if !m.file_type().is_file()=>return Err(format!("Not a regular file: {}",path.display())),
        Ok(m) if m.len()>max as u64=>return Err("Scene/recovery file exceeds size limit".into()),
        Ok(_)=>{},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),
        Err(e)=>return Err(e.to_string()),
    }
    let file=fs::File::open(path).map_err(|e|e.to_string())?;
    let mut bytes=Vec::new();
    file.take(max as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>max{return Err("Scene/recovery file exceeds size limit".into());}
    Ok(Some(bytes))
}
pub(crate) fn revision(path:&Path)->Result<Option<SceneRevision>,String>{
    Ok(read_bounded(path,MAX_SCENE_BYTES)?.map(|b|SceneRevision::of_bytes(&b)))
}

struct Stage(PathBuf);
impl Drop for Stage {fn drop(&mut self){let _=fs::remove_file(&self.0);}}

pub(crate) fn publish(path:&Path,bytes:&[u8],exclusive:bool,before:impl FnOnce()->Result<(),String>)->Result<(),String>{
    if let Some(parent)=path.parent(){fs::create_dir_all(parent).map_err(|e|e.to_string())?;}
    let mut random=[0u8;12];
    getrandom::fill(&mut random).map_err(|_|"Temporary file entropy unavailable")?;
    let suffix=random.iter().map(|v|format!("{v:02x}")).collect::<Vec<_>>().join("");
    let tmp=path.with_extension(format!("{}.tmp",suffix));
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e|e.to_string())?;
    let stage=Stage(tmp);
    let written=file.write_all(bytes).and_then(|_|file.sync_all());
    drop(file);
    written.map_err(|e|e.to_string())?;
    if !exclusive {
        match fs::symlink_metadata(path) {
            Ok(metadata) if !metadata.file_type().is_file()=>return Err("Refusing to replace a non-regular file".into()),
            Ok(_)=>{},
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
            Err(e)=>return Err(e.to_string()),
        }
    }
    before()?;
    if exclusive {fs::hard_link(&stage.0,path)}else{fs::rename(&stage.0,path)}.map_err(|e|e.to_string())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn injected_pre_publish_failure_preserves_last_file_and_cleans_stage(){
        let root=crate::infrastructure::host_process::RunDirectory::create().unwrap();
        let path=root.0.join("level.scene");
        fs::write(&path,b"old scene").unwrap();
        assert!(publish(&path,b"new scene",false,||Err("injected write fault".into())).is_err());
        assert_eq!(fs::read(&path).unwrap(),b"old scene");
        assert_eq!(fs::read_dir(&root.0).unwrap().count(),1);
        publish(&path,b"new scene",false,||Ok(())).unwrap();
        assert_eq!(fs::read(&path).unwrap(),b"new scene");
        assert!(publish(&path,b"collision",true,||Ok(())).is_err());
        assert_eq!(fs::read(&path).unwrap(),b"new scene");
    }
    #[cfg(windows)]
    #[test]
    fn windows_locked_destination_preserves_bytes_and_cleans_stage(){
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        let root=crate::infrastructure::host_process::RunDirectory::create().unwrap();
        let path=root.0.join("locked.scene");
        fs::write(&path,b"last saved").unwrap();
        let lock=fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&path).unwrap();
        assert!(publish(&path,b"replacement",false,||Ok(())).is_err());
        drop(lock);
        assert_eq!(fs::read(&path).unwrap(),b"last saved");
        assert_eq!(fs::read_dir(&root.0).unwrap().count(),1);
        publish(&path,b"replacement",false,||Ok(())).unwrap();
    }

}
