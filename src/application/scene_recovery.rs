//! Project/user-local crash recovery. Recovery records never target the
//! original asset when restored; they are copied into new untitled documents.
use crate::{application::ports::SceneRevision,domain::Scene};
use serde::{Deserialize,Serialize};
pub const MAX_RECOVERY_RECORDS:usize=32;
pub const MAX_RECOVERY_BYTES:usize=32*1024*1024;
#[derive(Clone,Serialize,Deserialize)]
pub struct RecoveryRecord{
    pub schema:u32,
    pub key:String,
    pub source_url:Option<String>,
    pub captured_ms:u64,
    pub revision:SceneRevision,
    pub scene:Scene,
}
#[derive(Clone,Debug)]
pub struct RecoveryInfo{
    pub key:String,pub scene_name:String,pub source_url:Option<String>,pub captured_ms:u64,
}
#[derive(Default)]
pub struct RecoveryListing{
    pub records:Vec<RecoveryInfo>,
    pub warnings:Vec<String>,
}
pub fn valid_key(key:&str)->bool{
    !key.is_empty()&&key.len()<=128&&key.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-')
}
impl RecoveryRecord{
    pub fn new(key:String,source_url:Option<String>,scene:Scene)->Result<Self,String>{
        if !valid_key(&key){return Err("Invalid recovery key".into())}
        let revision=SceneRevision::of_scene(&scene)?;
        let captured_ms=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default().as_millis().min(u64::MAX as u128) as u64;
        Ok(Self{schema:1,key,source_url,captured_ms,revision,scene})
    }
    pub fn validate(&self,expected_key:&str)->Result<(),String>{
        if self.schema!=1||!valid_key(expected_key)||self.key!=expected_key{return Err("Invalid recovery identity/schema".into())}
        if SceneRevision::of_scene(&self.scene)?!=self.revision{return Err("Recovery snapshot checksum mismatch".into())}
        self.scene.validate_loaded_graph()

    }
    pub fn info(&self)->RecoveryInfo{RecoveryInfo{key:self.key.clone(),scene_name:self.scene.name.clone(),source_url:self.source_url.clone(),captured_ms:self.captured_ms}}
}
pub trait SceneRecoveryStore{
    fn save(&self,record:&RecoveryRecord)->Result<(),String>;
    fn list(&self)->Result<RecoveryListing,String>;
    fn load(&self,key:&str)->Result<RecoveryRecord,String>;
    fn remove(&self,key:&str)->Result<(),String>;
}
