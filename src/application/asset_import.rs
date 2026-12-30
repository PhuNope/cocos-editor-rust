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
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportedSubasset{pub id:String,pub key:String,pub kind:String,pub name:String}
#[derive(Clone,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportCatalog{pub kind:String,pub details:Vec<String>,pub subassets:Vec<ImportedSubasset>}
impl ImportCatalog{
    pub fn add(&mut self,source:&str,key:&str,kind:&str,name:&str)->Result<(),String>{
        if self.subassets.len()>=128||key.is_empty()||key.len()>100||kind.len()>64||self.subassets.iter().any(|s|s.key==key){return Err("Invalid or excessive imported subassets".into())}
        let name:String=name.chars().filter(|c|!c.is_control()).take(100).collect();
        self.subassets.push(ImportedSubasset{id:crate::domain::asset::uuid_for_url(&format!("import-subasset-v1/{source}/{key}")),key:key.into(),kind:kind.into(),name});
        Ok(())
    }
    pub fn validate(&self,source:&str)->Result<(),String>{
        if self.kind.is_empty()||self.kind.len()>64||self.details.len()>32||self.details.iter().any(|d|d.len()>512)||self.subassets.len()>128{return Err("Invalid import catalog limits".into())}
        let mut rebuilt=Self{kind:self.kind.clone(),details:self.details.clone(),subassets:Vec::new()};
        for item in &self.subassets{rebuilt.add(source,&item.key,&item.kind,&item.name)?;}
        if rebuilt!=*self{return Err("Invalid imported subasset identity".into())}Ok(())
    }
}
#[derive(Debug)]
pub struct ImportResult{
    pub outcome:ImportOutcome,pub fingerprint:String,pub url:String,
    pub thumbnail:Option<ImportThumbnail>,pub dependencies:usize,pub catalog:ImportCatalog
}
#[derive(Debug)]
pub struct QueueResult{pub job:ImportJob,pub result:Result<ImportResult,String>}
pub fn supported(a:&crate::domain::asset::AssetInfo)->bool{
    let ext=a.name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    !a.is_dir && match a.asset_type.as_str(){
        "renderer"=>ext=="renderer","material"=>ext=="mtl",
        "texture"=>matches!(ext.as_str(),"png"|"jpg"|"jpeg"),
        "audio"=>ext=="wav","animation"=>ext=="anim","animation-clip"=>ext=="animclip","font"=>matches!(ext.as_str(),"ttf"|"otf"),
        "model"=>matches!(ext.as_str(),"mesh"|"gltf"|"glb"),_=>false
    }
}
