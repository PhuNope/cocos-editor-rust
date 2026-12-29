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

fn count_value(value:&Value,id:&str)->usize{
    match value{
        Value::Asset(Some(uuid))=>usize::from(uuid==id),
        Value::Array(a)=>a.iter().map(|v|count_value(v,id)).sum(),
        Value::Object{fields,..}=>fields.values().map(|v|count_value(v,id)).sum(),
        _=>0
    }
}
fn count_component(c:&Component,id:&str)->usize{c.props.values().map(|v|count_value(v,id)).sum()}
fn count_node(n:&Node,id:&str)->usize{
    usize::from(n.prefab.as_ref().is_some_and(|l|l.asset==id))+
        n.components.iter().map(|c|count_component(c,id)).sum::<usize>()
}
fn count_source(kind:&str,text:&str,id:&str,effect_id:Option<&str>)->Result<usize,String>{
    match kind{
        "scene"=>{let s:Scene=serde_json::from_str(text).map_err(|e|e.to_string())?;Ok(s.nodes().map(|n|count_node(n,id)).sum())}
        "prefab"=>match PrefabFile::from_json(text)?{
            PrefabFile::Prefab(p)=>{if p.kind!="prefab"{return Err("Expected prefab".into())}Ok(p.nodes.iter().map(|n|count_node(n,id)).sum())}
            PrefabFile::Variant(v)=>{
                let o=&v.overrides;
                Ok(usize::from(v.base==id)+o.nodes.values().map(|n|
                    n.components.iter().flat_map(|c|c.props.values()).map(|v|count_value(v,id)).sum::<usize>()
                    +n.added_components.iter().map(|c|count_component(c,id)).sum::<usize>()
                ).sum::<usize>()+o.added.iter().flat_map(|a|a.nodes.iter()).map(|n|count_node(n,id)).sum::<usize>())
            }
        },
        "scriptable"=>{let s=ScriptableAsset::from_json(text)?;Ok(s.props.values().map(|v|count_value(v,id)).sum())},
        "renderer"=>{let s=RendererAsset::parse(text.as_bytes())?;Ok(s.features.iter().flat_map(|f|f.props.values()).map(|v|count_value(v,id)).sum())},
        "material"=>{let m=Material::parse(text)?;
            Ok(usize::from(effect_id==Some(m.effect.as_str()))+m.passes.iter().flatten().map(|f|count_value(&f.value,id)).sum::<usize>())},
        _=>Err("Unsupported document type".into())
    }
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
    for owner in assets.iter().filter(|a|!a.is_dir&&matches!(a.asset_type.as_str(),"scene"|"prefab"|"scriptable"|"renderer"|"material")){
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
