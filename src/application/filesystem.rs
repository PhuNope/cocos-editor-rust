//! Read-only FileSystem navigation and a bounded, explicit saved-document audit.
use crate::domain::{asset::AssetInfo,Node,Component,Scene,Value};
use crate::domain::{prefab::PrefabFile,scriptable::ScriptableAsset,renderer_asset::RendererAsset,material::Material};
use super::{ports::AssetRepository,recent_assets::RecentAsset};

const FAVORITES_LIMIT:usize=128;
const AUDIT_LIMIT:u64=32*1024*1024;
const FILE_LIMIT:u64=512*1024;

/// Only a unique UUID resolves. Before migration keep the old exact path contract.
pub fn resolve_entry<'a>(entry:&RecentAsset,assets:&'a [AssetInfo],migrated:bool)->Option<&'a AssetInfo>{
    let mut matched=assets.iter().filter(|a|a.uuid==entry.uuid);
    let a=matched.next()?;
    if matched.next().is_some()||(!migrated&&a.url!=entry.url){return None}
    Some(a)
}

#[derive(Default)]
pub struct FavoriteAssets{entries:Vec<RecentAsset>}
impl FavoriteAssets{
    pub fn entries(&self)->&[RecentAsset]{&self.entries}
    pub fn from_json(value:&serde_json::Value)->Self{
        let mut result=Self::default();
        if let Some(items)=value.as_array(){
            for item in items.iter().take(FAVORITES_LIMIT){
                if let Ok(e)=serde_json::from_value::<RecentAsset>(item.clone())&&e.valid()
                    && !result.entries.iter().any(|old|old.uuid==e.uuid){result.entries.push(e);}
            }
        }
        result
    }
    pub fn json(&self)->serde_json::Value{serde_json::to_value(&self.entries).unwrap_or_default()}
    pub fn toggle(&mut self,e:RecentAsset)->Result<bool,String>{
        if !e.valid(){return Err("Invalid asset identity".into())}
        if self.remove(&e.uuid){return Ok(false)}
        if self.entries.len()>=FAVORITES_LIMIT{return Err("Favorites limit (128) reached".into())}
        self.entries.push(e);Ok(true)
    }
    pub fn remove(&mut self,uuid:&str)->bool{
        let before=self.entries.len();self.entries.retain(|e|e.uuid!=uuid);before!=self.entries.len()
    }
    pub fn clear(&mut self){self.entries.clear();}
}

#[derive(Clone,Debug)]
pub struct DependencyOwner{pub asset:RecentAsset,pub references:usize}
#[derive(Clone,Debug)]
pub struct DependencyReport{pub target:RecentAsset,pub owners:Vec<DependencyOwner>,pub scanned:usize,pub skipped:Vec<String>}

#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) enum SourceRef{Asset(String),NativeEffect(String)}
fn collect_value(value:&Value,out:&mut Vec<SourceRef>){
    match value{
        Value::Asset(Some(uuid))=>out.push(SourceRef::Asset(uuid.clone())),
        Value::Array(a)=>for v in a{collect_value(v,out)},
        Value::Object{fields,..}=>for v in fields.values(){collect_value(v,out)},
        _=>{}
    }
}
fn collect_props(p:&std::collections::BTreeMap<String,Value>,out:&mut Vec<SourceRef>)->Result<(),String>{for v in p.values(){collect_value(v,out)}
    out.extend(crate::domain::semantic::managed_authoring::external_assets(p)?.into_iter().map(SourceRef::Asset));Ok(())}
fn collect_component(c:&Component,out:&mut Vec<SourceRef>)->Result<(),String>{collect_props(&c.props,out)}
fn collect_node(n:&Node,out:&mut Vec<SourceRef>)->Result<(),String>{
    if let Some(link)=&n.prefab{out.push(SourceRef::Asset(link.asset.clone()));}
    for c in &n.components{collect_component(c,out)?;}Ok(())
}
/// The single typed saved-document traversal used by owner and bundle reports.
pub(crate) fn source_references(kind:&str,text:&str)->Result<Vec<SourceRef>,String>{
    let mut out=Vec::new();
    match kind{
        "scene"=>{let s:Scene=serde_json::from_str(text).map_err(|e|e.to_string())?;for n in s.nodes(){collect_node(n,&mut out)?;}}
        "prefab"=>match PrefabFile::from_json(text)?{
            PrefabFile::Prefab(p)=>{if p.kind!="prefab"{return Err("Expected prefab".into())}for n in &p.nodes{collect_node(n,&mut out)?;}}
            PrefabFile::Variant(v)=>{
                out.push(SourceRef::Asset(v.base));
                let o=&v.overrides;
                for n in o.nodes.values(){
                    for c in &n.components{collect_props(&c.props,&mut out)?;}
                    for c in &n.added_components{collect_component(c,&mut out)?;}
                }
                for n in o.added.iter().flat_map(|a|a.nodes.iter()){collect_node(n,&mut out)?;}
                for delta in o.managed_component_overrides.values(){
                    for c in &delta.added{collect_component(c,&mut out)?;}
                    for e in delta.edits.values(){
                        let props=e.props.iter().filter_map(|(k,v)|v.as_ref().map(|v|(k.clone(),v.clone()))).collect();
                        collect_props(&props,&mut out)?;
                        if let Some(g)=&e.graph{out.extend(crate::domain::semantic::managed_delta::external_assets(g).into_iter().map(SourceRef::Asset));}
                    }
                }
            }
        },
        "scriptable"=>{let s=ScriptableAsset::from_json(text)?;collect_props(&s.props,&mut out)?;},
        "renderer"=>{let s=RendererAsset::parse(text.as_bytes())?;for v in s.features.iter().flat_map(|f|f.props.values()){collect_value(v,&mut out)}},
        "advancedmesh"=>{
            let recipe:crate::domain::advanced_tools::Recipe=serde_json::from_str(text).map_err(|e|e.to_string())?;
            recipe.validate()?;
            if let crate::domain::advanced_tools::RecipeBody::Grid{source_uuid,..}=recipe.body{out.push(SourceRef::Asset(source_uuid));}
        },
        "material"=>{let m=Material::parse(text)?;out.push(SourceRef::NativeEffect(m.effect));for f in m.passes.iter().flatten(){collect_value(&f.value,&mut out)}},
        _=>return Err("Unsupported document type".into())
    };
    Ok(out)
}
fn count_source(kind:&str,text:&str,id:&str,effect_id:Option<&str>)->Result<usize,String>{
    Ok(source_references(kind,text)?.iter().filter(|r|match r{
        SourceRef::Asset(uuid)=>uuid==id,
        SourceRef::NativeEffect(uuid)=>effect_id==Some(uuid.as_str())
    }).count())
}

/// Direct stored references only; no transitive edges or unsaved edits. Failed
/// parsing/limits are reported, not interpreted as zero references.
pub fn dependency_owners(repo:&dyn AssetRepository,entry:&RecentAsset)->Result<DependencyReport,String>{
    let assets=repo.scan()?;
    let target=resolve_entry(entry,&assets,repo.identity_migrated())
        .filter(|a|!a.is_dir).ok_or("Asset is missing or identity is ambiguous")?;
    // Cocos Effects have a second distinct native UUID; only accept a unique
    // validated .meta identity. A duplicate or broken Effect cannot be guessed.
    let mut skipped=Vec::new();
    let effect_id=if target.asset_type=="effect"{
        let id=repo.native_effect_id(&target.url)?;
        let mut count=0;
        for a in assets.iter().filter(|a|a.asset_type=="effect"){
            match repo.native_effect_id(&a.url){
                Ok(other) if other==id=>count+=1,
                Ok(_)=>{},
                Err(e)=>skipped.push(format!("{}: {e}",a.url))
            }
        }
        if count!=1{return Err("Ambiguous native Effect UUID".into())}
        Some(id)
    }else{None};
    let mut report=DependencyReport{
        target:RecentAsset{uuid:target.uuid.clone(),url:target.url.clone()},
        owners:Vec::new(),scanned:0,skipped
    };
    let mut budget=AUDIT_LIMIT;
    for owner in assets.iter().filter(|a|!a.is_dir&&matches!(a.asset_type.as_str(),"scene"|"prefab"|"scriptable"|"renderer"|"material"|"advancedmesh")){
        if owner.size>FILE_LIMIT||owner.size>budget{
            report.skipped.push(format!("{}: audit byte budget exceeded",owner.url));continue;
        }
        // Reserve the full per-file upper bound only while reading; count actual
        // bytes afterwards so concurrent edits cannot defeat the global budget.
        let limit=FILE_LIMIT.min(budget);
        let result=repo.read_dependency_text(&owner.url,limit);
        match result{
            Ok(text) if text.len() as u64<=limit=>{
                budget-=text.len() as u64;
                match count_source(&owner.asset_type,&text,&target.uuid,effect_id.as_deref()){
                    Ok(n)=>{report.scanned+=1;if n>0{report.owners.push(DependencyOwner{asset:RecentAsset{uuid:owner.uuid.clone(),url:owner.url.clone()},references:n});}},
                    Err(e)=>report.skipped.push(format!("{}: {e}",owner.url))
                }
            }
            Ok(_)=>report.skipped.push(format!("{}: audit byte budget exceeded",owner.url)),
            Err(e)=>report.skipped.push(format!("{}: {e}",owner.url))
        }
    }
    report.owners.sort_by(|a,b|a.asset.url.cmp(&b.asset.url));
    Ok(report)
}
