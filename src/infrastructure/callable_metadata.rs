//! EV2 read-only consumer for an explicitly generated callable catalog.
use std::{fs::File,io::Read,path::Path};
use crate::domain::signals::callable_catalog::CallableCatalog;
const LIMIT:u64=8*1024*1024;
pub fn load_callable_catalog(path:&Path)->Result<CallableCatalog,String>{
    let context=|e:String|format!("{}: {e}",path.display());
    let meta=std::fs::symlink_metadata(path).map_err(|e|context(e.to_string()))?;
    if !meta.file_type().is_file(){return Err(context("callable metadata must be a regular file".into()))}
    if meta.len()>LIMIT{return Err(context("callable metadata exceeds 8 MiB".into()))}
    let mut bytes=Vec::new();
    File::open(path).map_err(|e|context(e.to_string()))?.take(LIMIT+1).read_to_end(&mut bytes).map_err(|e|context(e.to_string()))?;
    CallableCatalog::parse(&bytes).map_err(context)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn adapter_rejects_directory_and_oversized_file(){
        let dir=std::env::temp_dir().join(format!("cocos-callable-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let _cleanup=Cleanup(dir.clone());
        assert!(load_callable_catalog(&dir).unwrap_err().contains("regular file"));
        let file=dir.join("large.json");File::create(&file).unwrap().set_len(LIMIT+1).unwrap();
        assert!(load_callable_catalog(&file).unwrap_err().contains("exceeds 8 MiB"));
        std::fs::write(&file,b"{}").unwrap();assert!(load_callable_catalog(&file).is_err());
    }
}
