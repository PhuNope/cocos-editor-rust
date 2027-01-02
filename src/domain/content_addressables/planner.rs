//! AB1 saved addressable metadata. No writer or runtime format admission.
use super::{check,slug,uuid,address,SAFE,Result};
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
fn kind(s:&str)->bool{s.len()<=64&&super::ty(s)}
fn generated(s:&str)->bool{s.strip_prefix("ab-shared-").is_some_and(|v|v.len()==12&&v.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')))}
fn unique<T>(xs:&[T],cap:usize,key:impl Fn(&T)->&str,valid:impl Fn(&T)->bool)->Result<()>{
    check(xs.len()<=cap,"AB1 quota")?;let mut seen=BTreeSet::new();for x in xs{check(valid(x)&&seen.insert(key(x)),"AB1 invalid/duplicate member")?;}Ok(())
}
fn slugs(xs:&[String],cap:usize)->Result<()>{unique(xs,cap,|x|x,|x|slug(x))}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Entry{pub uuid:String,pub kind:String,#[serde(deserialize_with="super::nullable")]pub address:Option<String>,pub labels:Vec<String>}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Collector{pub bundle_id:String,pub kinds:Vec<String>,pub address_rule:AddressRule,pub labels:Vec<String>}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="kebab-case")]
pub enum AddressRule{RelativePath,Uuid,None}
#[derive(Clone,Copy,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="kebab-case")]
pub enum PackingMode{#[default]PerBundle,PackAll,Custom}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="lowercase")]
pub enum Mode{Debug,Release}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="lowercase")]
pub enum Scope{Local,Remote}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="kebab-case")]
pub enum Activation{Boot,OnDemand}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct DeliveryPolicy{pub bundle_id:String,pub scope:Scope,pub channel:String,pub activation:Activation}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ArchiveGroup{pub id:String,pub bundle_ids:Vec<String>}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Profile{
    pub id:String,pub package_id:String,pub generation:u64,pub mode:Mode,pub packing_mode:PackingMode,pub pack_all_name:String,
    pub selected_bundles:Vec<String>,pub archive_groups:Vec<ArchiveGroup>,pub policies:Vec<DeliveryPolicy>,
    #[serde(default,skip_serializing_if="WebSettings::is_default")]pub web:WebSettings,
    #[serde(default,skip_serializing_if="Option::is_none")]pub engine_features:Option<EngineFeatures>,
}
pub const BF6_MUTABLE_FEATURES:&[&str]=&["animation","audio","graphics","skeletal-animation","sorting-2d","tween","video","webview"];
#[derive(Clone,Copy,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="kebab-case")]
pub enum EngineBaseline{FullEngine,#[default]ProjectClipped,BundleLazy}
#[derive(Clone,Copy,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="kebab-case")]
pub enum EngineFeatureMode{#[default]Auto,Include,Strip,ForceBoot}
impl EngineFeatureMode{pub fn label(self)->&'static str{match self{Self::Auto=>"Auto",Self::Include=>"Include",Self::Strip=>"Strip",Self::ForceBoot=>"Force Boot"}}}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct FeatureOverride{pub feature:String,pub mode:EngineFeatureMode}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct BundleFeatureOverride{pub bundle_id:String,pub overrides:Vec<FeatureOverride>}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct EngineFeatures{pub version:u32,pub baseline:EngineBaseline,pub overrides:Vec<FeatureOverride>,pub bundles:Vec<BundleFeatureOverride>}
impl Default for EngineFeatures{fn default()->Self{Self{version:1,baseline:EngineBaseline::ProjectClipped,overrides:vec![],bundles:vec![]}}}
impl EngineFeatures{
 pub fn validate(&self,names:&BTreeSet<String>)->Result<()>{check(self.version==1,"BF6 policy version")?;
  let rows=|xs:&[FeatureOverride]|unique(xs,BF6_MUTABLE_FEATURES.len(),|x|&x.feature,|x|BF6_MUTABLE_FEATURES.contains(&x.feature.as_str()));
  rows(&self.overrides)?;unique(&self.bundles,65,|x|&x.bundle_id,|b|names.contains(&b.bundle_id))?;for b in &self.bundles{rows(&b.overrides)?;}Ok(())
 }
 pub fn effective(&self,bundle:Option<&str>,feature:&str)->Option<EngineFeatureMode>{bundle.and_then(|id|self.bundles.iter().find(|b|b.bundle_id==id)).and_then(|b|b.overrides.iter().find(|r|r.feature==feature)).or_else(||self.overrides.iter().find(|r|r.feature==feature)).map(|r|r.mode)}
 pub fn explicit(&self,bundle:Option<&str>,feature:&str)->Option<EngineFeatureMode>{match bundle{Some(id)=>self.bundles.iter().find(|b|b.bundle_id==id).and_then(|b|b.overrides.iter().find(|r|r.feature==feature)),None=>self.overrides.iter().find(|r|r.feature==feature)}.map(|r|r.mode)}
 pub fn set(&mut self,bundle:Option<&str>,feature:&str,mode:Option<EngineFeatureMode>){if !BF6_MUTABLE_FEATURES.contains(&feature){return}let rows=match bundle{None=>&mut self.overrides,Some(id)=>{if !self.bundles.iter().any(|b|b.bundle_id==id){self.bundles.push(BundleFeatureOverride{bundle_id:id.into(),overrides:vec![]});} &mut self.bundles.iter_mut().find(|b|b.bundle_id==id).unwrap().overrides}};rows.retain(|r|r.feature!=feature);if let Some(mode)=mode{rows.push(FeatureOverride{feature:feature.into(),mode});rows.sort_by(|a,b|a.feature.cmp(&b.feature));}self.bundles.retain(|b|!b.overrides.is_empty());self.bundles.sort_by(|a,b|a.bundle_id.cmp(&b.bundle_id));}
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct WebSettings{pub persist_data:bool,pub max_installed_bytes:Option<u64>,pub max_archive_bytes:Option<u64>,pub max_boot_archive_bytes:Option<u64>}
impl Default for WebSettings{fn default()->Self{Self{persist_data:true,max_installed_bytes:None,max_archive_bytes:None,max_boot_archive_bytes:None}}}
impl WebSettings{
    pub fn is_default(&self)->bool{self==&Self::default()}
    pub fn validate(&self)->Result<()>{check([self.max_installed_bytes,self.max_archive_bytes,self.max_boot_archive_bytes].into_iter().flatten().all(|v|v<=1024*1024*1024),"AB7 Web packed size budget bounds")}
}
impl Default for Profile{fn default()->Self{Self{id:"default".into(),package_id:"main".into(),generation:1,mode:Mode::Release,packing_mode:PackingMode::PerBundle,pack_all_name:"game".into(),selected_bundles:vec![],archive_groups:vec![],policies:vec![],web:WebSettings::default(),engine_features:None}}}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Settings{pub version:u32,pub entries:Vec<Entry>,pub collectors:Vec<Collector>,pub profiles:Vec<Profile>,pub selected:String}
impl Default for Settings{fn default()->Self{Self{version:1,entries:vec![],collectors:vec![],profiles:vec![Profile::default()],selected:"default".into()}}}
impl Settings{
    pub fn validate(&self,names:&BTreeSet<String>)->Result<()>{
        check(self.version==1,"AB1 settings version")?;
        let known=|s:&str|slug(s)&&names.contains(s);
        unique(&self.entries,8192,|e|&e.uuid,|e|uuid(&e.uuid)&&kind(&e.kind)&&e.address.as_deref().is_none_or(address))?;
        let mut addresses=BTreeSet::new();
        for e in &self.entries{slugs(&e.labels,128)?;if let Some(a)=&e.address{check(addresses.insert(a.as_str()),"AB1 duplicate address")?;}}
        unique(&self.collectors,64,|c|&c.bundle_id,|c|known(&c.bundle_id))?;
        for c in &self.collectors{unique(&c.kinds,128,|k|k,|k|kind(k))?;slugs(&c.labels,128)?;}
        unique(&self.profiles,16,|p|&p.id,|p|slug(&p.id)&&slug(&p.package_id)&&p.generation>0&&p.generation<=SAFE&&slug(&p.pack_all_name))?;
        check(self.profiles.iter().any(|p|p.id==self.selected),"AB1 selected profile missing")?;
        for p in &self.profiles{
            p.web.validate()?;if let Some(policy)=&p.engine_features{policy.validate(names)?;}
            unique(&p.selected_bundles,65,|b|b,|b|known(b))?;
            unique(&p.policies,65,|b|&b.bundle_id,|b|known(&b.bundle_id)&&slug(&b.channel))?;
            unique(&p.archive_groups,128,|g|&g.id,|g|slug(&g.id)&&!g.bundle_ids.is_empty())?;
            let mut members=BTreeSet::new();
            for g in &p.archive_groups{unique(&g.bundle_ids,128,|b|b,|b|known(b)||generated(b))?;for b in &g.bundle_ids{check(members.insert(b.as_str()),"AB1 bundle assigned twice")?;}}
            check(p.packing_mode==PackingMode::Custom||p.archive_groups.is_empty(),"AB1 hidden custom assignments")?;
        }Ok(())
    }
}
/// Advisory capture: source identities/bytes, not imported runtime evidence.
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SourceRow{pub uuid:String,pub url:String,pub kind:String,pub bundle:String,pub bytes:u64,pub source_sha256:String,pub import_key:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct LogicalRow{pub id:String,pub dependencies:Vec<String>}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Edge{pub from:String,pub to:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Issue{pub kind:String,pub owner:String,pub detail:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Inventory{pub bundles:Vec<LogicalRow>,pub assets:Vec<SourceRow>,pub edges:Vec<Edge>,pub issues:Vec<Issue>,pub excluded_scripts:usize}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Request{pub version:u32,pub config:Settings,pub profile_id:String,pub inventory:Inventory,pub source_fingerprint:String}
pub fn canonical<T:Serialize>(x:&T)->Result<Vec<u8>>{
    let v=serde_json::to_value(x).map_err(|e|e.to_string())?;serde_json::to_vec(&v).map_err(|e|e.to_string())
}
pub fn digest<T:Serialize>(x:&T)->Result<String>{use sha2::{Sha256,Digest};Ok(format!("{:x}",Sha256::digest(canonical(x)?)))}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn ab7_web_cache_and_budget_roundtrip(){
        let mut p=Profile::default();let old=serde_json::to_value(&p).unwrap();assert!(old.get("web").is_none());
        p.web.persist_data=false;p.web.max_archive_bytes=Some(123);let v=serde_json::to_value(&p).unwrap();assert_eq!(v["web"]["persistData"],false);
        assert_eq!(serde_json::from_value::<Profile>(v).unwrap(),p);
        assert_eq!(serde_json::from_value::<Profile>(old).unwrap().web,WebSettings::default());
        p.web.max_archive_bytes=Some(u64::MAX);assert!(p.web.validate().is_err());
    }
    #[test]
    fn ab1_shared_config_and_request_dto(){
        let g:serde_json::Value=serde_json::from_str(include_str!("../../../tests/fixtures/ab1/ab1-golden.json")).unwrap();
        let cases=g["cases"].as_array().unwrap();assert_eq!(cases.len(),21);
        for c in cases{
            let r:Request=serde_json::from_value(c["request"].clone()).unwrap();
            assert_eq!(serde_json::to_value(&r).unwrap(),c["request"],"wire roundtrip {}",c["name"]);
            // Some cases intentionally violate graph/asset invariants only the
            // planner can see. Validate the matching saved-config negative subset here.
            let names=r.inventory.bundles.iter().map(|b|b.id.clone()).collect();
            let cfg=r.config.validate(&names);
            if ["duplicate address","duplicate assignment","hidden custom assignments"].contains(&c["name"].as_str().unwrap()){assert!(cfg.is_err());}
            if c["accept"]==true{assert!(cfg.is_ok());assert_eq!(digest(&r.inventory).unwrap(),r.source_fingerprint);}
        }
    }
}

#[cfg(test)]
mod bf6_tests{
 use super::*;
 #[test]fn saved_engine_features_roundtrip_inheritance_and_legacy_default(){
  let mut p=Profile::default();assert!(serde_json::to_value(&p).unwrap().get("engineFeatures").is_none());
  let mut e=EngineFeatures{baseline:EngineBaseline::BundleLazy,..Default::default()};
  e.set(None,"audio",Some(EngineFeatureMode::Include));e.set(Some("levels"),"audio",Some(EngineFeatureMode::Strip));
  assert_eq!(e.effective(Some("main"),"audio"),Some(EngineFeatureMode::Include));assert_eq!(e.effective(Some("levels"),"audio"),Some(EngineFeatureMode::Strip));
  e.set(Some("levels"),"audio",None);assert_eq!(e.effective(Some("levels"),"audio"),Some(EngineFeatureMode::Include));assert!(e.bundles.is_empty());
  e.set(Some("levels"),"tween",Some(EngineFeatureMode::ForceBoot));p.engine_features=Some(e);let raw=serde_json::to_value(&p).unwrap();
  assert_eq!(raw["engineFeatures"]["baseline"],"bundle-lazy");assert_eq!(serde_json::from_value::<Profile>(raw).unwrap(),p);let names=["main".into(),"levels".into()].into_iter().collect();assert!(p.engine_features.as_ref().unwrap().validate(&names).is_ok());
  let mut invalid=p.engine_features.unwrap();invalid.overrides.push(FeatureOverride{feature:"physics-2d".into(),mode:EngineFeatureMode::Include});assert!(invalid.validate(&names).is_err());
 }
}
