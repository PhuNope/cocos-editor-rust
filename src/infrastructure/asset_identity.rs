//! Atomic versioned project identity metadata, independent of Cocos .meta UUIDs.
//! The legacy URL-derived identity is unchanged until explicit registration.
use std::{collections::{BTreeMap,BTreeSet},fs,path::{Path,PathBuf}};
use serde::{Deserialize,Serialize};
use crate::domain::{asset::{AssetInfo,uuid_for_url},asset_identity::{IdentityReport,IdentityRow,IdentityStatus}};
use super::{atomic_scene_file,fs_repos::ProjectPaths};
const LIMIT:usize=4*1024*1024;
const MAX_ROWS:usize=40_000;

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct Row { url:String,uuid:String,is_dir:bool }
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire { version:u32,rows:Vec<Row>,#[serde(default)] retired:Vec<String> }

pub(crate) struct Index { paths:ProjectPaths, original:Option<Vec<u8>>, rows:BTreeMap<String,Row>,retired:BTreeSet<String>,owners:BTreeMap<String,Vec<String>>,folded:BTreeMap<String,String> }
fn path(root:&Path)->PathBuf{root.join("settings").join("asset-identities.json")}
fn valid_uuid(s:&str)->bool{s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')})}
fn valid_url(url:&str)->bool{
    url.len()<=2048&&url.strip_prefix("db://assets/").is_some_and(|rel|!rel.is_empty()&&rel.split('/').all(|s|!s.is_empty()&&!s.starts_with('.')&&!s.to_ascii_lowercase().ends_with(".meta")&&!s.to_ascii_lowercase().ends_with(".tmp")&&!s.ends_with('.')&&!s.ends_with(' ')&&!s.contains(['\\',':'])&&!s.chars().any(char::is_control)))
}
fn under(url:&str,root:&str)->bool{url==root||url.strip_prefix(root).is_some_and(|r|r.starts_with('/'))}
fn extension(url:&str)->Option<String>{Path::new(url).extension().and_then(|s|s.to_str()).map(str::to_ascii_lowercase)}
fn plain(meta:&fs::Metadata)->bool{
    if meta.file_type().is_symlink(){return false}
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return false}}
    true
}
pub(crate) fn plain_path(paths:&ProjectPaths,url:&str)->Result<PathBuf,String>{
    let p=paths.to_path(url)?;
    let base=paths.assets_dir();
    let root=fs::symlink_metadata(&base).map_err(|e|e.to_string())?;
    if !root.is_dir()||!plain(&root){return Err("Assets root must be a plain directory".into())}
    let mut current=base.clone();
    for part in p.strip_prefix(&base).map_err(|_|"Asset outside project")?.components(){
        current.push(part.as_os_str());
        let meta=fs::symlink_metadata(&current).map_err(|e|e.to_string())?;
        if !plain(&meta){return Err("Asset symlink/reparse point is not supported".into())}
    }
    Ok(p)
}
pub(crate) fn plain_asset(meta:&fs::Metadata)->bool{plain(meta)}
fn settings_safe(root:&Path)->Result<(),String>{
    match fs::symlink_metadata(root.join("settings")){
        Ok(meta) if !meta.is_dir()||!plain(&meta)=>Err("Settings must be a plain directory".into()),
        Ok(_)=>Ok(()),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),
        Err(e)=>Err(e.to_string())
    }
}
fn random_uuid()->Result<String,String>{
    let mut r=[0u8;16];getrandom::fill(&mut r).map_err(|_|"Asset identity entropy unavailable")?;
    r[6]=(r[6]&0x0f)|0x40;r[8]=(r[8]&0x3f)|0x80;
    let s=r.iter().map(|b|format!("{b:02x}")).collect::<String>();
    Ok(format!("{}-{}-{}-{}-{}",&s[..8],&s[8..12],&s[12..16],&s[16..20],&s[20..]))
}
impl Index {
    pub(crate) fn load(root:&Path)->Result<Self,String>{
        settings_safe(root)?;
        let original=atomic_scene_file::read_bounded(&path(root),LIMIT)?;
        let mut rows=BTreeMap::new();let mut retired=BTreeSet::new();let mut names=BTreeSet::new();
        if let Some(bytes)=&original{
            let wire:Wire=serde_json::from_slice(bytes).map_err(|e|format!("Asset identity metadata invalid: {e}"))?;
            if wire.version!=1||wire.rows.len()>MAX_ROWS{return Err("Unsupported asset identity metadata version or size".into())}
            if wire.retired.len()>MAX_ROWS{return Err("Retired identity limit".into())}
            for id in wire.retired{if !valid_uuid(&id)||!retired.insert(id){return Err("Invalid or duplicate retired identity".into())}}
            for r in wire.rows{
                if !valid_url(&r.url)||!valid_uuid(&r.uuid)||r.uuid==uuid_for_url("db://assets")||retired.contains(&r.uuid)||!names.insert(r.url.to_ascii_lowercase())||rows.insert(r.url.clone(),r).is_some(){
                    return Err("Malformed or duplicate asset identity URL".into());
                }
            }
        }
        let mut owners:BTreeMap<String,Vec<String>>=BTreeMap::new();
        let mut folded=BTreeMap::new();
        for r in rows.values(){owners.entry(r.uuid.clone()).or_default().push(r.url.clone());folded.insert(r.url.to_ascii_lowercase(),r.url.clone());}
        Ok(Self{paths:ProjectPaths{root:root.to_owned()},original,rows,retired,owners,folded})
    }
    fn legacy_or_registered(&self,url:&str)->String{
        self.rows.get(url).map(|r|r.uuid.clone()).unwrap_or_else(||uuid_for_url(url))
    }
    pub(crate) fn resolve(&self,url:&str)->Result<String,String>{
        if url=="db://assets"{return Ok(uuid_for_url(url))}
        if !valid_url(url){return Err("Invalid asset identity URL".into())}
        let key=self.legacy_or_registered(url);
        if self.retired.contains(&key)||self.owners.get(&key).is_some_and(|urls|urls.iter().any(|u|u!=url))||self.folded.get(&url.to_ascii_lowercase()).is_some_and(|u|u!=url){return Err("Asset UUID collision; open Asset Identity".into())}
        if let Some(row)=self.rows.get(url){
            let p=plain_path(&self.paths,url)?;
            if p.is_dir()!=row.is_dir{return Err("Registered asset kind changed; repair identity explicitly".into())}
        }else if self.migrated(){
            return Err("Unregistered asset; open Asset Identity to migrate or repair external move".into())
        }
        Ok(key)
    }
    pub(crate) fn report(&self,assets:&[AssetInfo])->IdentityReport{
        let actual:BTreeMap<_,_>=assets.iter().filter(|a|a.url!="db://assets").map(|a|(a.url.as_str(),a)).collect();
        let mut rows:Vec<_>=actual.values().map(|a|IdentityRow{
            url:a.url.clone(),uuid:self.legacy_or_registered(&a.url),is_dir:a.is_dir,
            status:match self.rows.get(&a.url){
                None=>IdentityStatus::Legacy,
                Some(r) if r.is_dir==a.is_dir=>IdentityStatus::Tracked,
                Some(_)=>IdentityStatus::Collision,
            }
        }).collect();
        rows.extend(self.rows.values().filter(|r|!actual.contains_key(r.url.as_str())).map(|r|
            IdentityRow{url:r.url.clone(),uuid:r.uuid.clone(),is_dir:r.is_dir,status:IdentityStatus::Missing}));
        let mut counts=BTreeMap::new();
        for r in &rows{*counts.entry(r.uuid.clone()).or_insert(0usize)+=1;}
        for r in &mut rows{if r.status!=IdentityStatus::Missing&&(counts[&r.uuid]>1||self.retired.contains(&r.uuid)){r.status=IdentityStatus::Collision;}}
        rows.sort_by(|a,b|a.url.cmp(&b.url));
        IdentityReport{migrated:self.original.is_some(),rows}
    }
    pub(crate) fn apply(&self,assets:&mut[AssetInfo])->Result<(),String>{
        let report=self.report(assets);
        if report.rows.iter().any(|r|r.status==IdentityStatus::Collision){
            return Err("Asset identity collision; open Node/Asset Identity to repair".into());
        }
        if self.migrated()&&report.rows.iter().any(|r|r.status==IdentityStatus::Legacy){
            return Err("Unregistered asset paths; open Asset Identity to register or repair external move".into());
        }
        for a in assets{if let Some(row)=self.rows.get(&a.url){a.uuid=row.uuid.clone();}}
        Ok(())
    }
    fn fresh(&self,assets:&[AssetInfo])->Result<String,String>{
        let used:BTreeSet<_>=self.rows.values().map(|r|r.uuid.clone()).chain(self.retired.iter().cloned()).chain(assets.iter().map(|a|a.uuid.clone())).collect();
        for _ in 0..8{let id=random_uuid()?;if !used.contains(&id){return Ok(id)}}
        Err("Could not allocate unique asset UUID".into())
    }
    pub(crate) fn register_created(&mut self,url:&str,is_dir:bool)->Result<bool,String>{
        if !self.migrated(){return Ok(false)}
        if !valid_url(url){return Err("Invalid registered asset URL".into())}
        if self.rows.keys().any(|key|key.eq_ignore_ascii_case(url)){return Err("Asset path already has reserved metadata; repair or retire first".into())}
        let mut id=uuid_for_url(url);
        if self.retired.contains(&id)||self.rows.values().any(|r|r.uuid==id)||id==uuid_for_url("db://assets"){id=self.fresh(&[])?;}
        self.rows.insert(url.into(),Row{url:url.into(),uuid:id,is_dir});Ok(true)
    }
    pub(crate) fn register_all(&mut self,assets:&[AssetInfo])->Result<usize,String>{
        let report=self.report(assets);
        if report.rows.iter().any(|r|r.status==IdentityStatus::Missing){return Err("Repair missing asset metadata before migration".into())}
        // Existing registered IDs are inviolate during migration.
        let actual:BTreeMap<_,_>=assets.iter().map(|a|(a.url.as_str(),a)).collect();
        let mut used=self.retired.clone();used.insert(uuid_for_url("db://assets"));
        for r in self.rows.values(){
            if !used.insert(r.uuid.clone()){return Err("Repair registered UUID collision before migration".into())}
            if actual.get(r.url.as_str()).is_none_or(|a|a.is_dir!=r.is_dir){return Err("Registered asset kind changed".into())}
        }
        let mut count=0;
        for a in assets.iter().filter(|a|a.url!="db://assets"){
            if self.rows.contains_key(&a.url){continue}
            if !valid_url(&a.url){return Err("Invalid asset URL for metadata".into())}
            let mut id=uuid_for_url(&a.url);
            if used.contains(&id){id=self.fresh(assets)?;}
            used.insert(id.clone());
            self.rows.insert(a.url.clone(),Row{url:a.url.clone(),uuid:id,is_dir:a.is_dir});
            count+=1;
        }
        Ok(count)
    }
    pub(crate) fn remap_prefix(&mut self,old:&str,new:&str)->Result<(),String>{
        if !valid_url(old)||!valid_url(new)||old==new||under(new,old){return Err("Invalid asset transfer".into())}
        let mapped:Vec<_>=self.rows.values().filter(|r|under(&r.url,old)).cloned().collect();
        if mapped.is_empty(){return Err("Source identity missing".into())}
        for r in &mapped{
            let to=format!("{new}{}",r.url.strip_prefix(old).unwrap());
            if self.rows.contains_key(&to){return Err("Destination identity already exists; repair metadata first".into())}
        }
        for mut row in mapped{
            self.rows.remove(&row.url);
            row.url=format!("{new}{}",row.url.strip_prefix(old).unwrap());
            self.rows.insert(row.url.clone(),row);
        }
        Ok(())
    }
    pub(crate) fn repair_move(&mut self,assets:&[AssetInfo],old:&str,new:&str)->Result<(),String>{
        if assets.iter().any(|a|under(&a.url,old)){return Err("Old asset path is still present".into())}
        let a=assets.iter().find(|a|a.url==new).ok_or("New asset path missing")?;
        let r=self.rows.get(old).ok_or("Missing old registered identity")?;
        if a.is_dir!=r.is_dir||(!r.is_dir&&extension(old)!=extension(new)){return Err("Repair target kind or extension mismatch".into())}
        if self.rows.contains_key(new){return Err("Repair target already registered".into())}
        for r in self.rows.values().filter(|r|under(&r.url,old)){
            let to=format!("{new}{}",r.url.strip_prefix(old).unwrap());
            let a=assets.iter().find(|a|a.url==to).ok_or("Repair target missing a registered descendant")?;
            if r.is_dir!=a.is_dir{return Err("Repair target descendant kind mismatch".into())}
        }
        self.remap_prefix(old,new)
    }
    pub(crate) fn repair_collision(&mut self,assets:&[AssetInfo],keep:&str,change:&str)->Result<(),String>{
        if keep==change{return Err("Choose two distinct assets".into())}
        let keep_asset=assets.iter().find(|a|a.url==keep).ok_or("Surviving asset missing")?;
        let change_asset=assets.iter().find(|a|a.url==change).ok_or("Changed asset missing")?;
        let old=self.legacy_or_registered(keep);
        if old!=self.legacy_or_registered(change){return Err("Selected assets do not share an identity".into())}
        let new=self.fresh(assets)?;
        self.rows.insert(keep.into(),Row{url:keep.into(),uuid:old,is_dir:keep_asset.is_dir});
        self.rows.insert(change.into(),Row{url:change.into(),uuid:new,is_dir:change_asset.is_dir});
        Ok(())
    }
    pub(crate) fn remove_prefix(&mut self,url:&str){
        let old:Vec<_>=self.rows.values().filter(|r|under(&r.url,url)).map(|r|r.uuid.clone()).collect();
        self.rows.retain(|k,_|!under(k,url));
        for id in old{if !self.rows.values().any(|r|r.uuid==id){self.retired.insert(id);}}
    }
    pub(crate) fn retire_missing(&mut self,assets:&[AssetInfo],url:&str)->Result<(),String>{
        if !self.rows.contains_key(url)||assets.iter().any(|a|under(&a.url,url)){
            return Err("Select a completely missing registered asset path".into())
        }
        self.remove_prefix(url);Ok(())
    }
    pub(crate) fn migrated(&self)->bool{self.original.is_some()}
    pub(crate) fn verify_current(&self)->Result<(),String>{
        settings_safe(&self.paths.root)?;
        if atomic_scene_file::read_bounded(&path(&self.paths.root),LIMIT)?!=self.original{
            return Err("Asset identity metadata changed during operation".into());
        }
        Ok(())
    }
    pub(crate) fn save(&self)->Result<(),String>{
        if self.rows.len()>MAX_ROWS||self.retired.len()>MAX_ROWS{return Err("Asset metadata entry limit".into())}
        let wire=Wire{version:1,rows:self.rows.values().cloned().collect(),retired:self.retired.iter().cloned().collect()};
        let bytes=serde_json::to_vec_pretty(&wire).map_err(|e|e.to_string())?;
        if bytes.len()>LIMIT{return Err("Asset metadata byte budget exceeded".into())}
        let file=path(&self.paths.root);
        settings_safe(&self.paths.root)?;
        atomic_scene_file::publish(&file,&bytes,self.original.is_none(),||{
            if atomic_scene_file::read_bounded(&file,LIMIT)?!=self.original{return Err("Asset metadata changed externally; reload".into())}
            Ok(())
        })
    }
}
pub(crate) fn identity_at(root:&Path,url:&str)->Result<String,String>{Index::load(root)?.resolve(url)}
