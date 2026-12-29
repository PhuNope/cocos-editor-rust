//! Versioned offline editor import contract. Cached artifacts are not Engine assets.
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum ImportPreset{Small,#[default] Standard,Large}
impl ImportPreset{
    pub fn edge(self)->u32{match self{Self::Small=>64,Self::Standard=>128,Self::Large=>256}}
    pub fn label(self)->&'static str{match self{Self::Small=>"Small (64)",Self::Standard=>"Standard (128)",Self::Large=>"Large (256)"}}
}
#[derive(Clone,Debug)]
pub struct ImportJob{pub uuid:String,pub url:String,pub preset:ImportPreset,pub force:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ImportOutcome{CacheHit,Imported}
#[derive(Debug)]
pub struct ImportThumbnail{pub width:u32,pub height:u32,pub rgba:Vec<u8>}
#[derive(Debug)]
pub struct ImportResult{
    pub outcome:ImportOutcome,pub fingerprint:String,pub url:String,
    pub thumbnail:Option<ImportThumbnail>,pub dependencies:usize
}
#[derive(Debug)]
pub struct QueueResult{pub job:ImportJob,pub result:Result<ImportResult,String>}
pub fn supported(a:&crate::domain::asset::AssetInfo)->bool{
    !a.is_dir && (a.asset_type=="renderer" ||
       a.asset_type=="texture" && matches!(a.name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str(),"png"|"jpg"|"jpeg"))
}
