//! Versioned project bundle metadata and deterministic read-only dependency graph.
//! This is planning/audit, not Engine runtime packaging.
use std::collections::{BTreeMap,BTreeSet,VecDeque};
use serde::{Deserialize,Serialize};
use crate::domain::asset::AssetInfo;
use super::{ports::AssetRepository,recent_assets::RecentAsset,filesystem::{resolve_entry,source_references,SourceRef}};
const MAX_BUNDLES:usize=64;
const MAX_ASSETS:usize=10000;
const MAX_EDGES:usize=50000;
const AUDIT_BYTES:u64=32*1024*1024;
const MAIN:&str="main";
const EDITOR:&str="editor-only";

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleDefinition{pub id:String,pub root:RecentAsset,pub dependencies:Vec<String>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleConfig{pub version:u32,pub main_dependencies:Vec<String>,pub bundles:Vec<BundleDefinition>}
impl Default for BundleConfig{fn default()->Self{Self{version:1,main_dependencies:vec![],bundles:vec![]}}}
fn valid_name(id:&str)->bool{!id.is_empty()&&id.len()<=40&&id.bytes().next().is_some_and(|b|b.is_ascii_lowercase())&&id.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')&&id!=MAIN&&id!=EDITOR}
fn under(url:&str,root:&str)->bool{url==root||url.strip_prefix(root).is_some_and(|rest|rest.starts_with('/'))}
fn reachable(graph:&BTreeMap<String,BTreeSet<String>>,root:&str)->BTreeSet<String>{
    let mut seen=BTreeSet::new();let mut queue=VecDeque::from([root.to_owned()]);
    while let Some(id)=queue.pop_front(){if let Some(out)=graph.get(&id){for dest in out{if seen.insert(dest.clone()){queue.push_back(dest.clone());}}}}
    seen
}
fn cycle_members(graph:&BTreeMap<String,BTreeSet<String>>)->Vec<String>{
    graph.keys().filter(|id|reachable(graph,id).contains(*id)).cloned().collect()
}
struct Resolved{roots:BTreeMap<String,String>,declared:BTreeMap<String,BTreeSet<String>>}
fn resolve(cfg:&BundleConfig,assets:&[AssetInfo],migrated:bool)->Result<Resolved,String>{
    if cfg.version!=1||cfg.bundles.len()>MAX_BUNDLES{return Err("Unsupported bundle config version or too many bundles".into())}
    let mut roots:BTreeMap<String,String>=BTreeMap::from([(MAIN.into(),"db://assets".into())]);
    let mut declared=BTreeMap::<String,BTreeSet<String>>::new();
    for b in &cfg.bundles{
        if !valid_name(&b.id)||roots.contains_key(&b.id)||!b.root.valid(){return Err(format!("Invalid or duplicate bundle id {}",b.id))}
        let folder=resolve_entry(&b.root,assets,migrated).filter(|a|a.is_dir&&!a.editor_only&&a.url!="db://assets").ok_or_else(||format!("Bundle {} has missing/ambiguous/editor-only root",b.id))?;
        if roots.iter().any(|(id,root)|id!=MAIN&&(under(&folder.url,root)||under(root,&folder.url))){return Err("Overlapping bundle roots are not allowed".into())}
        roots.insert(b.id.clone(),folder.url.clone());
    }
    for (id,deps) in std::iter::once((MAIN.to_owned(),&cfg.main_dependencies)).chain(cfg.bundles.iter().map(|b|(b.id.clone(),&b.dependencies))){
        let set:BTreeSet<_>=deps.iter().cloned().collect();
        if set.len()!=deps.len()||set.iter().any(|d|d==&id||!roots.contains_key(d)){return Err(format!("Invalid dependency declaration for {id}"))}
        declared.insert(id,set);
    }
    let cycles=cycle_members(&declared);if !cycles.is_empty(){return Err(format!("Declared bundle cycle: {}",cycles.join(", ")))}
    Ok(Resolved{roots,declared})
}
impl BundleConfig{
    pub fn validate(&self,repo:&dyn AssetRepository)->Result<(),String>{resolve(self,&repo.scan()?,repo.identity_migrated()).map(|_|())}
}

#[derive(Clone,Debug,Serialize)]
pub struct BundleAsset{pub uuid:String,pub url:String,pub kind:String,pub bundle:String,pub bytes:u64}
#[derive(Clone,Debug,Serialize)]
pub struct BundleSummary{pub id:String,pub root:String,pub assets:usize,pub source_bytes:u64,pub declared:Vec<String>}
#[derive(Clone,Debug,Serialize)]
pub struct DependencyEdge{pub from:String,pub to:String,pub references:usize}
#[derive(Clone,Debug,Serialize)]
pub struct BundleEdge{pub from:String,pub to:String,pub references:usize,pub declared_access:bool}
#[derive(Clone,Debug,Serialize)]
pub struct ReportIssue{pub kind:String,pub owner:String,pub detail:String}
#[derive(Clone,Debug,Serialize)]
pub struct BundleReport{
    pub version:u32,pub coverage:String,pub bundles:Vec<BundleSummary>,pub assets:Vec<BundleAsset>,
    pub edges:Vec<DependencyEdge>,pub bundle_edges:Vec<BundleEdge>,pub issues:Vec<ReportIssue>,pub parsed_sources:usize
}
impl BundleReport{
    pub fn reachable(&self,id:&str)->BTreeSet<String>{
        let mut graph:BTreeMap<String,BTreeSet<String>>=BTreeMap::new();
        for e in &self.edges{graph.entry(e.from.clone()).or_default().insert(e.to.clone());}
        let mut out=reachable(&graph,id);out.remove(id);out
    }
    pub fn json(&self)->Result<String,String>{serde_json::to_string_pretty(self).map_err(|e|e.to_string())}
}
fn issue(out:&mut Vec<ReportIssue>,kind:&str,owner:&str,detail:impl Into<String>){
    out.push(ReportIssue{kind:kind.into(),owner:owner.into(),detail:detail.into()});
}
fn native_animation_refs(text:&str)->Result<Vec<String>,String>{
    let json:serde_json::Value=serde_json::from_str(text).map_err(|e|e.to_string())?;
    if !(json["__type__"]=="cc.AnimationClip"||json.as_array().is_some_and(|a|a.iter().any(|v|v["__type__"]=="cc.AnimationClip"))){return Err("Expected AnimationClip".into())}
    fn collect(v:&serde_json::Value,out:&mut Vec<String>){match v{
        serde_json::Value::Array(a)=>for v in a{collect(v,out)},
        serde_json::Value::Object(o)=>{if let Some(id)=o.get("__uuid__").and_then(|v|v.as_str()){out.push(id.to_owned());}for v in o.values(){collect(v,out)}},
        _=>{}
    }}
    let mut out=vec![];collect(&json,&mut out);Ok(out)
}
pub fn build_report(repo:&dyn AssetRepository,cfg:&BundleConfig)->Result<BundleReport,String>{
    let mut assets=repo.scan()?;assets.sort_by(|a,b|a.url.cmp(&b.url));if assets.len()>MAX_ASSETS{return Err("Bundle inventory limit exceeded".into())}
    let resolved=resolve(cfg,&assets,repo.identity_migrated())?;
    let mut report=BundleReport{version:1,coverage:"Saved typed Scene/Prefab/ScriptableObject/Renderer/Material, glTF local URI, AnimationClip native references. No script analysis, unsaved edits, runtime packing or safe-delete proof.".into(),
        bundles:vec![],assets:vec![],edges:vec![],bundle_edges:vec![],issues:vec![],parsed_sources:0};
    let mut summaries:BTreeMap<String,BundleSummary>=resolved.roots.iter().map(|(id,root)|(id.clone(),BundleSummary{id:id.clone(),root:root.clone(),assets:0,source_bytes:0,declared:resolved.declared[id].iter().cloned().collect()})).collect();
    let mut by_id=BTreeMap::new();let mut by_url=BTreeMap::new();
    for a in assets.iter().filter(|a|!a.is_dir){
        let bundle=if a.editor_only{EDITOR.to_owned()}else{resolved.roots.iter().find(|(id,root)|id.as_str()!=MAIN&&under(&a.url,root)).map(|(id,_)|id.clone()).unwrap_or_else(||MAIN.into())};
        if let Some(b)=summaries.get_mut(&bundle){b.assets+=1;b.source_bytes=b.source_bytes.checked_add(a.size).ok_or("Bundle size overflow")?;}
        let i=report.assets.len();
        if by_id.insert(a.uuid.clone(),i).is_some()||by_url.insert(a.url.clone(),i).is_some(){return Err("Ambiguous asset identity in bundle inventory".into())}
        report.assets.push(BundleAsset{uuid:a.uuid.clone(),url:a.url.clone(),kind:a.asset_type.clone(),bundle,bytes:a.size});
    }
    report.bundles=summaries.into_values().collect();
    let mut effects:BTreeMap<String,Vec<String>>=BTreeMap::new();
    for a in assets.iter().filter(|a|a.asset_type=="effect"&&!a.is_dir){
        match repo.native_effect_id(&a.url){Ok(id)=>effects.entry(id).or_default().push(a.uuid.clone()),Err(e)=>issue(&mut report.issues,"skipped-source",&a.url,e)}
    }
    let mut edges:BTreeMap<(String,String),usize>=BTreeMap::new();
    let mut budget=AUDIT_BYTES;
    for a in assets.iter().filter(|a|!a.is_dir){
        let model=a.asset_type=="model"&&(a.url.to_ascii_lowercase().ends_with(".gltf")||a.url.to_ascii_lowercase().ends_with(".glb"));
        let typed=matches!(a.asset_type.as_str(),"scene"|"prefab"|"scriptable"|"renderer"|"material"|"animation"|"animation-clip"|"uitheme"|"uilocale"|"shadergraph"|"particle");
        if !model&&!typed{continue}
        let limit=budget.min(if model{16*1024*1024}else{512*1024});
        if a.size>limit||limit==0{issue(&mut report.issues,"skipped-source",&a.url,"Dependency audit byte budget exceeded");continue}
        // Reserve the declared size for total budget. Typed readers enforce a
        // per-file bound, and model files receive the exact admitted byte cap.
        let result:Result<Vec<Option<String>>,String>=if model{
            repo.model_dependency_uris(&a.url,a.size).map(|uris|uris.into_iter().map(|(u,minimum)|{
                let url=format!("{}/{}",a.url.rsplit_once('/').map_or("db://assets",|v|v.0),u);
                if let Some(&i)=by_url.get(&url){if report.assets[i].bytes<minimum{issue(&mut report.issues,"truncated-reference",&a.url,format!("glTF dependency {url} is shorter than declared"));}Some(report.assets[i].uuid.clone())}
                else{issue(&mut report.issues,"missing-reference",&a.url,format!("Missing glTF URI {url}"));None}
            }).collect())
        }else{
            repo.read_dependency_text(&a.url,a.size).and_then(|text|{
                if a.asset_type=="shadergraph"{let value:crate::domain::shader_graph::Graph=serde_json::from_str(&text).map_err(|e|e.to_string())?;value.compile()?;return Ok(vec![])}
                if a.asset_type=="particle"{let value:crate::domain::particles::Emitter=serde_json::from_str(&text).map_err(|e|e.to_string())?;value.validate()?;return Ok(vec![])}
                if a.asset_type=="uitheme"{let value:crate::domain::ui_authoring::Theme=serde_json::from_str(&text).map_err(|e|e.to_string())?;value.validate()?;return Ok(vec![])}
                if a.asset_type=="uilocale"{let value:crate::domain::ui_authoring::Locale=serde_json::from_str(&text).map_err(|e|e.to_string())?;value.validate()?;return Ok(vec![])}
                if a.asset_type=="animation-clip"{crate::domain::animation_asset::ClipAsset::parse(&text)?;return Ok(vec![])}
                if a.asset_type=="animation"{
                    let refs=native_animation_refs(&text)?;
                    for id in refs{issue(&mut report.issues,"unresolved-native-reference",&a.url,format!("Native animation UUID {id} requires explicit mapping"));}
                    return Ok(vec![])
                }
                Ok(source_references(&a.asset_type,&text)?.into_iter().map(|r|match r{
                    SourceRef::Asset(id)=>Some(id),SourceRef::NativeEffect(id)=>match effects.get(&id){
                        Some(ids) if ids.len()==1=>Some(ids[0].clone()),
                        Some(_)=>{issue(&mut report.issues,"ambiguous-reference",&a.url,format!("Duplicate native Effect {id}"));None},
                        None=>{issue(&mut report.issues,"missing-reference",&a.url,format!("Missing project native Effect {id}"));None}
                    }
                }).collect())
            })
        };
        budget-=a.size;
        match result{
            Ok(refs)=>{report.parsed_sources+=1;for id in refs.into_iter().flatten(){
                if !by_id.contains_key(&id){issue(&mut report.issues,"missing-reference",&a.url,format!("Missing asset UUID {id}"));continue}
                if edges.len()>=MAX_EDGES&&!edges.contains_key(&(a.uuid.clone(),id.clone())){return Err("Dependency edge limit exceeded".into())}
                *edges.entry((a.uuid.clone(),id)).or_default()+=1;
            }},
            Err(e)=>issue(&mut report.issues,"skipped-source",&a.url,e)
        }
        if report.issues.len()>MAX_EDGES{return Err("Dependency diagnostic limit exceeded".into())}
    }
    let access:BTreeMap<_,_>=resolved.declared.keys().map(|id|(id.clone(),reachable(&resolved.declared,id))).collect();
    let mut cross=BTreeMap::<(String,String),usize>::new();let mut observed=BTreeMap::<String,BTreeSet<String>>::new();
    for ((from,to),references) in edges{
        let a=&report.assets[by_id[&from]];let b=&report.assets[by_id[&to]];
        if a.bundle!=EDITOR&&b.bundle==EDITOR{issue(&mut report.issues,"runtime-to-editor",&a.url,format!("References editor-only {}",b.url));}
        else if a.bundle!=EDITOR&&b.bundle!=EDITOR&&a.bundle!=b.bundle{
            let allowed=access[&a.bundle].contains(&b.bundle);
            if !allowed{issue(&mut report.issues,"undeclared-bundle-dependency",&a.url,format!("{} → {} ({})",a.bundle,b.bundle,b.url));}
            observed.entry(a.bundle.clone()).or_default().insert(b.bundle.clone());
            *cross.entry((a.bundle.clone(),b.bundle.clone())).or_default()+=references;
        }
        report.edges.push(DependencyEdge{from,to,references});
    }
    for id in cycle_members(&observed){issue(&mut report.issues,"observed-bundle-cycle",&id,"Observed references form a cycle between bundles");}
    report.bundle_edges=cross.into_iter().map(|((from,to),references)|BundleEdge{declared_access:access[&from].contains(&to),from,to,references}).collect();
    if report.issues.len()>MAX_EDGES{return Err("Dependency diagnostic limit exceeded".into())}
    report.issues.sort_by(|a,b|(&a.kind,&a.owner,&a.detail).cmp(&(&b.kind,&b.owner,&b.detail)));
    Ok(report)
}
