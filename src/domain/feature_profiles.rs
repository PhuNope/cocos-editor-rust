//! FC2 typed, non-authoritative Engine catalog and planning receipt.
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};
fn unique_selection<'de,D:serde::Deserializer<'de>>(d:D)->Result<BTreeMap<String,String>,D::Error>{
    struct Visit;
    impl<'de> serde::de::Visitor<'de> for Visit{
        type Value=BTreeMap<String,String>;
        fn expecting(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"unique feature selections")}
        fn visit_map<A:serde::de::MapAccess<'de>>(self,mut a:A)->Result<Self::Value,A::Error>{
            let mut out=BTreeMap::new();
            while let Some((k,v))=a.next_entry::<String,String>()?{
                if out.insert(k,v).is_some()||out.len()>128{return Err(serde::de::Error::custom("Duplicate or excessive feature selection"))}
            }Ok(out)
        }
    }
    d.deserialize_map(Visit)
}
pub const MAX_PROFILES:usize=32;
pub const MAX_RECEIPT_BYTES:usize=1024*1024;
pub const MAX_CATALOG_BYTES:usize=128*1024;
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Quality{pub tier:String,pub render_scale_percent:u32,pub particle_budget:u32,#[serde(rename="textureBudgetMiB")]pub texture_budget_mib:u32}
impl Default for Quality{fn default()->Self{Self{tier:"medium".into(),render_scale_percent:100,particle_budget:1024,texture_budget_mib:256}}}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{
    pub version:u32,pub id:String,pub label:String,pub target:String,pub architecture:String,pub distribution:String,pub mode:String,pub template:String,
    pub quality:Quality,#[serde(deserialize_with="unique_selection")]pub selection:BTreeMap<String,String>,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profiles{pub version:u32,pub profiles:Vec<Profile>,pub selected:Option<String>}
impl Default for Profiles{fn default()->Self{Self{version:1,profiles:vec![],selected:None}}}
#[derive(Clone,Debug)]
pub struct ProfilesDocument{pub config:Profiles,pub revision:Option<String>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Target{pub id:String,pub os:String,pub backend:String,pub architectures:Vec<String>,pub distributions:Vec<String>,pub architecture_distributions:BTreeMap<String,Vec<String>>,pub capabilities:Vec<String>,pub qualification:String}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feature{pub id:String,pub requires:Vec<String>,pub capabilities:Vec<String>,pub mandatory:bool}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template{pub id:String,pub label:String,pub enable:Vec<String>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct QualityLimits{pub tiers:Vec<String>,pub render_scale_percent:[u32;2],pub particle_budget:[u32;2],#[serde(rename="textureBudgetMiB")]pub texture_budget_mib:[u32;2]}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Catalog{
    pub version:u32,pub status:String,pub build_qualified:bool,pub catalog_sha256:String,pub schema_sha256:String,pub tool_sha256:String,
    pub targets:Vec<Target>,pub features:Vec<Feature>,pub distribution_denied_capabilities:BTreeMap<String,Vec<String>>,pub templates:Vec<Template>,pub modes:Vec<String>,pub policies:Vec<String>,pub quality:QualityLimits,pub fingerprint:String,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inputs{pub enable:Vec<String>,pub required:Vec<String>,pub preserve:Vec<String>,pub disable:Vec<String>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalPolicy{pub enable:Vec<String>,pub disable:Vec<String>,pub preserve:Vec<String>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reason{pub kind:String,pub root:String,pub chain:Vec<String>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conflict{pub root:String,pub kind:String,pub message:String}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceWitness{pub source:String,pub location:String,pub kind:String,pub sha256:String}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Row{pub id:String,pub selection:String,pub state:String,pub supported:bool,pub unsupported_reason:Option<String>,pub qualification:String,pub included:Option<bool>,pub requires:Vec<String>,pub capabilities:Vec<String>,pub reasons:Vec<Reason>,pub witness_count:usize,pub witnesses:Vec<SourceWitness>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Discovery{pub fingerprint:String,pub files:usize,pub witnesses:usize,pub open_findings:usize,pub closure_status:String,pub required:Vec<String>,pub source_preserve:Vec<String>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Receipt{pub version:u32,pub status:String,pub build_qualified:bool,pub qualification:String,pub profile:Profile,pub profile_sha256:String,pub catalog_sha256:String,pub schema_sha256:String,pub tool_sha256:String,pub catalog_fingerprint:String,pub discovery:Discovery,pub global:GlobalPolicy,pub inputs:Inputs,pub rows:Vec<Row>,pub plan:Option<serde_json::Value>,pub conflict:Option<String>,pub conflicts:Vec<Conflict>,pub cache_key:String,pub limitations:Vec<String>,pub fingerprint:String}
#[derive(Clone,Debug)]
pub struct Snapshot{pub receipt:Receipt,pub raw:String}
/// FC3 intent can enter only the checked GD15 saved export worker. Never normal Build/Preview.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildIntent{pub profile_id:String,pub cache_key:String}
impl BuildIntent{
    pub fn validate(&self)->Result<(),String>{if !slug(&self.profile_id)||!sha(&self.cache_key){return Err("FC3 invalid clipping intent".into())}Ok(())}
    pub fn reject(&self)->String{format!("FC3 clipping profile '{}' requires an explicit saved WebGL2 export preset. Use Export Presets or clear clipping intent; normal Build/Preview cannot fall back.",self.profile_id)}
}
pub fn hash(bytes:impl AsRef<[u8]>)->String{format!("{:x}",Sha256::digest(bytes.as_ref()))}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn bounded(s:&str,n:usize)->bool{!s.trim().is_empty()&&s.chars().count()<=n&&!s.chars().any(char::is_control)}
fn id(s:&str)->bool{bounded(s,128)&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')}
pub fn slug(s:&str)->bool{id(s)&&s.len()<=40&&s.as_bytes()[0].is_ascii_alphanumeric()&&!matches!(s,"con"|"prn"|"aux"|"nul"|"com1"|"com2"|"com3"|"com4"|"com5"|"com6"|"com7"|"com8"|"com9"|"lpt1"|"lpt2"|"lpt3"|"lpt4"|"lpt5"|"lpt6"|"lpt7"|"lpt8"|"lpt9")}
fn list(v:&[String],limit:usize)->bool{v.len()<=limit&&v.iter().all(|x|id(x))&&v.iter().collect::<BTreeSet<_>>().len()==v.len()}
fn path(p:&str)->bool{bounded(p,512)&&!p.contains(['\\',':'])&&p.split('/').all(|s|!s.is_empty()&&s!="."&&s!="..")}
fn canonical(raw:&str,fingerprint:&str)->Result<(),String>{
    if !sha(fingerprint){return Err("Invalid FC2 fingerprint".into())}
    let ending=format!(",\"fingerprint\":\"{fingerprint}\"}}");
    let prefix=raw.trim_end_matches(['\r','\n']).strip_suffix(&ending).ok_or("Noncanonical FC2 receipt")?;
    if hash(format!("{prefix}}}"))!=fingerprint{return Err("FC2 receipt fingerprint mismatch".into())}Ok(())
}
impl Profile{
    pub fn structural(&self)->Result<(),String>{
        if self.version!=1||!slug(&self.id)||!bounded(&self.label,80)||![&self.target,&self.architecture,&self.distribution,&self.mode,&self.template,&self.quality.tier].into_iter().all(|x|id(x))||
            self.selection.len()>128||!self.selection.iter().all(|(k,v)|id(k)&&matches!(v.as_str(),"enable"|"disable"|"preserve")){return Err("Invalid feature profile fields".into())}Ok(())
    }
}
impl Catalog{
    pub fn parse(raw:&str)->Result<Self,String>{
        if raw.len()>MAX_CATALOG_BYTES{return Err("FC2 Engine catalog too large".into())}
        let c:Self=serde_json::from_str(raw).map_err(|e|e.to_string())?;canonical(raw,&c.fingerprint)?;
        if c.version!=1||c.status!="profile-catalog"||c.build_qualified||![&c.catalog_sha256,&c.schema_sha256,&c.tool_sha256].into_iter().all(|s|sha(s))||
            c.targets.is_empty()||c.targets.len()>32||c.features.is_empty()||c.features.len()>128||c.templates.is_empty()||c.templates.len()>32||
            c.modes.is_empty()||c.quality.tiers.is_empty()||!list(&c.modes,8)||!list(&c.policies,8)||!list(&c.quality.tiers,8)||c.policies.iter().cloned().collect::<BTreeSet<_>>()!=["enable","disable","preserve"].into_iter().map(String::from).collect()||
            !c.targets.iter().all(|t|id(&t.id)&&id(&t.os)&&id(&t.backend)&&!t.architectures.is_empty()&&list(&t.architectures,16)&&!t.distributions.is_empty()&&list(&t.distributions,16)&&t.architecture_distributions.len()==t.architectures.len()&&t.architectures.iter().all(|a|t.architecture_distributions.get(a).is_some_and(|d|!d.is_empty()&&list(d,16)&&d.iter().all(|v|t.distributions.contains(v))))&&list(&t.capabilities,32)&&t.qualification=="not-qualified")||
            !c.distribution_denied_capabilities.iter().all(|(k,v)|id(k)&&list(v,32))||!c.features.iter().all(|f|id(&f.id)&&list(&f.requires,128)&&list(&f.capabilities,32))||!c.templates.iter().all(|t|id(&t.id)&&bounded(&t.label,80)&&list(&t.enable,128)){return Err("Invalid FC2 Engine catalog shape".into())}
        let ids:BTreeSet<_>=c.features.iter().map(|x|x.id.as_str()).collect();
        if ids.len()!=c.features.len()||c.targets.iter().map(|t|&t.id).collect::<BTreeSet<_>>().len()!=c.targets.len()||c.templates.iter().map(|t|&t.id).collect::<BTreeSet<_>>().len()!=c.templates.len()||
            !c.features.iter().all(|x|x.requires.iter().all(|r|ids.contains(r.as_str())))||!c.templates.iter().all(|x|x.enable.iter().all(|r|ids.contains(r.as_str())))||
            [c.quality.render_scale_percent,c.quality.particle_budget,c.quality.texture_budget_mib].iter().any(|b|b[0]>b[1]||b[1]>10_000_000){return Err("Inconsistent FC2 catalog references".into())}Ok(c)
    }
    pub fn new_profile(&self,id:String)->Result<Profile,String>{
        let t=self.targets.iter().find(|t|t.id=="web-webgl2").unwrap_or(&self.targets[0]);
        let mut q=Quality::default();q.tier=self.quality.tiers.iter().find(|s|s.as_str()=="medium").unwrap_or(&self.quality.tiers[0]).clone();
        q.render_scale_percent=q.render_scale_percent.clamp(self.quality.render_scale_percent[0],self.quality.render_scale_percent[1]);
        q.particle_budget=q.particle_budget.clamp(self.quality.particle_budget[0],self.quality.particle_budget[1]);
        q.texture_budget_mib=q.texture_budget_mib.clamp(self.quality.texture_budget_mib[0],self.quality.texture_budget_mib[1]);
        let p=Profile{version:1,label:id.clone(),id,target:t.id.clone(),architecture:t.architectures[0].clone(),distribution:t.distributions[0].clone(),mode:self.modes.iter().find(|m|m.as_str()=="debug").unwrap_or(&self.modes[0]).clone(),template:self.templates.iter().find(|m|m.id=="custom").unwrap_or(&self.templates[0]).id.clone(),quality:q,selection:BTreeMap::new()};
        self.validate_profile(&p)?;Ok(p)
    }
    pub fn validate_profile(&self,p:&Profile)->Result<(),String>{
        p.structural()?;let t=self.targets.iter().find(|t|t.id==p.target).ok_or("Unknown Engine target")?;
        let inside=|n:u32,r:[u32;2]|(r[0]..=r[1]).contains(&n);
        if !t.architectures.contains(&p.architecture)||!t.architecture_distributions.get(&p.architecture).is_some_and(|d|d.contains(&p.distribution))||!self.modes.contains(&p.mode)||!self.templates.iter().any(|x|x.id==p.template)||!self.quality.tiers.contains(&p.quality.tier)||
            !inside(p.quality.render_scale_percent,self.quality.render_scale_percent)||!inside(p.quality.particle_budget,self.quality.particle_budget)||!inside(p.quality.texture_budget_mib,self.quality.texture_budget_mib)||
            !p.selection.keys().all(|k|self.features.iter().any(|f|&f.id==k)){return Err("Profile does not match current Engine catalog target/feature/quality candidates".into())}Ok(())
    }
}
impl Profiles{
    pub fn validate(&self,c:Option<&Catalog>)->Result<(),String>{
        if self.version!=1||self.profiles.len()>MAX_PROFILES||self.profiles.iter().map(|p|&p.id).collect::<BTreeSet<_>>().len()!=self.profiles.len()||self.selected.as_ref().is_some_and(|id|!self.profiles.iter().any(|p|&p.id==id)){return Err("Invalid/duplicate saved FC2 profiles".into())}
        for p in &self.profiles{p.structural()?;if let Some(c)=c{c.validate_profile(p)?}}Ok(())
    }
}
impl Snapshot{
    pub fn parse(raw:&str,request:&Profile,c:&Catalog)->Result<Self,String>{
        if raw.len()>MAX_RECEIPT_BYTES{return Err("FC2 receipt exceeds quota".into())}
        let r:Receipt=serde_json::from_str(raw).map_err(|e|e.to_string())?;canonical(raw,&r.fingerprint)?;
        c.validate_profile(&r.profile)?;
        if r.version!=1||r.status!="profile-advisory"||r.build_qualified||r.qualification!="not-qualified"||r.profile!=*request||r.catalog_fingerprint!=c.fingerprint||r.catalog_sha256!=c.catalog_sha256||r.schema_sha256!=c.schema_sha256||r.tool_sha256!=c.tool_sha256||
            ![&r.profile_sha256,&r.cache_key,&r.discovery.fingerprint].into_iter().all(|x|sha(x))||r.discovery.files>4096||r.discovery.witnesses>12000||r.discovery.open_findings>12000||!matches!(r.discovery.closure_status.as_str(),"review-required"|"captured-closure-checked"){return Err("FC2 receipt is not the requested unqualified snapshot".into())}
        let known=|v:&[String]|list(v,128)&&v.iter().all(|id|c.features.iter().any(|f|&f.id==id));
        if ![&r.inputs.enable,&r.inputs.required,&r.inputs.preserve,&r.inputs.disable,&r.global.enable,&r.global.disable,&r.global.preserve,&r.discovery.required,&r.discovery.source_preserve].into_iter().all(|v|known(v))||r.inputs.required!=r.discovery.required||r.global.preserve!=r.discovery.source_preserve||
            !r.global.enable.iter().all(|v|r.inputs.enable.contains(v))||!r.global.disable.iter().all(|v|r.inputs.disable.contains(v))||!r.global.preserve.iter().all(|v|r.inputs.preserve.contains(v)){return Err("FC2 lost required or global policy".into())}
        if r.rows.len()!=c.features.len()||r.rows.iter().map(|row|&row.id).collect::<BTreeSet<_>>().len()!=r.rows.len()||
            !r.rows.iter().all(|row|c.features.iter().find(|f|f.id==row.id).is_some_and(|f|row.requires==f.requires&&row.capabilities==f.capabilities)&&row.selection==request.selection.get(&row.id).map_or("auto",String::as_str)&&row.qualification=="not-qualified"&&
                matches!(row.state.as_str(),"mandatory"|"preserved"|"enabled"|"required"|"dependency"|"disabled"|"disabled-required"|"unsupported"|"not-requested")&&row.supported==row.unsupported_reason.is_none()&&row.reasons.len()<=512&&row.reasons.iter().all(|reason|known(&reason.chain)&&reason.chain.first()==Some(&reason.root)&&reason.chain.last()==Some(&row.id)&&matches!(reason.kind.as_str(),"mandatory"|"enable"|"required"|"preserve"))&&
                row.witness_count<=r.discovery.witnesses&&row.witnesses.len()<=4&&row.witnesses.len()<=row.witness_count&&row.witnesses.iter().all(|w|path(&w.source)&&bounded(&w.location,1000)&&bounded(&w.kind,128)&&sha(&w.sha256)))||
            r.conflicts.len()>4096||!r.conflicts.iter().all(|x|bounded(&x.root,128)&&bounded(&x.kind,128)&&bounded(&x.message,2048))||r.limitations.is_empty()||r.limitations.len()>16||!r.limitations.iter().all(|s|bounded(s,1000)){return Err("Invalid FC2 feature tree/reason evidence".into())}
        match (&r.plan,&r.conflict){
            (Some(p),None) if r.conflicts.is_empty()&&p["status"]=="planning-only"&&p["buildQualified"]==false&&p["target"]==request.target&&p["catalogSha256"]==c.catalog_sha256&&p["inputs"]==serde_json::to_value(&r.inputs).map_err(|e|e.to_string())?&&r.rows.iter().all(|row|row.included==Some(p["included"].as_array().is_some_and(|a|a.iter().any(|v|v.as_str()==Some(row.id.as_str())))))=>{},
            (None,Some(e)) if bounded(e,2048)&&!r.conflicts.is_empty()&&r.rows.iter().all(|row|row.included.is_none())=>{},
            _=>return Err("FC2 invalid planning result or conflict".into())
        }
        if hash(serde_json::to_vec(&r.profile).map_err(|e|e.to_string())?)!=r.profile_sha256{return Err("FC2 profile digest mismatch".into())}
        #[derive(Serialize)]
        #[serde(rename_all="camelCase")]
        struct Key<'a>{version:u32,profile_sha256:&'a str,catalog_fingerprint:&'a str,discovery_fingerprint:&'a str,inputs:&'a Inputs,plan_fingerprint:Option<&'a str>,conflicts:&'a Vec<Conflict>}
        let key=Key{version:1,profile_sha256:&r.profile_sha256,catalog_fingerprint:&r.catalog_fingerprint,discovery_fingerprint:&r.discovery.fingerprint,inputs:&r.inputs,plan_fingerprint:r.plan.as_ref().and_then(|p|p["fingerprint"].as_str()),conflicts:&r.conflicts};
        if hash(serde_json::to_vec(&key).map_err(|e|e.to_string())?)!=r.cache_key{return Err("FC2 cache key mismatch".into())}
        Ok(Self{receipt:r,raw:raw.trim_end_matches(['\r','\n']).into()})
    }
    pub fn intent(&self)->BuildIntent{BuildIntent{profile_id:self.receipt.profile.id.clone(),cache_key:self.receipt.cache_key.clone()}}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn rejects_duplicate_selection_and_build_intent_never_authorizes(){
        let raw=r#"{"version":1,"id":"ui","label":"UI","target":"web-webgl2","architecture":"browser","distribution":"static-web","mode":"debug","template":"custom","quality":{"tier":"medium","renderScalePercent":100,"particleBudget":100,"textureBudgetMiB":128},"selection":{"audio":"enable","audio":"disable"}}"#;
        assert!(serde_json::from_str::<Profile>(raw).is_err());
        let intent=BuildIntent{profile_id:"ui".into(),cache_key:"a".repeat(64)};
        assert!(intent.reject().contains("FC3"));
        let mut opts=crate::application::build::BuildOptions::default();assert!(opts.validate_module_mode().is_ok());
        opts.feature_profile_snapshot=Some(intent);assert!(opts.validate_module_mode().unwrap_err().contains("FC3"));
    }
}
