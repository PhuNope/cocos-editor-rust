//! FC4 checked resource closure, content-addressed objects and readback.
//! Engine owns the semantic graph; Rust independently validates identity,
//! selection, audit edges, metrics and materialized object inventory.
use super::{digest,FileRecord,ResourceRecord};
use crate::{application::{asset_bundles::BundleReport,build::BuildControl,export_presets::{script_asset,slug}},domain::feature_profiles::Snapshot};
use serde::{Deserialize,Serialize};
use std::{collections::{BTreeMap,BTreeSet},path::Path};
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct Asset{path:String,uuid:String,bundle:String,bytes:u64}
#[derive(Serialize)]
struct Edge{from:String,to:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Reason{kind:String,via:Option<String>,root:Option<String>}
#[derive(Clone,Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Row{pub path:String,pub uuid:String,pub bundle:String,pub bytes:u64,pub sha256:String,pub kind:String,pub decision:String,pub reason:Reason,pub artifact:Option<String>,#[serde(default)]pub dependencies:Vec<String>}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Summary{pub source_bytes:u64,pub retained_bytes:u64,pub physical_bytes:u64,pub pruned_bytes:u64,pub deduplicated_bytes:u64,pub source_count:usize,pub retained_count:usize,pub object_count:usize}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Plan{version:u32,status:String,target:String,profile_id:String,cache_key:String,discovery_fingerprint:String,scene:String,packs:Vec<String>,conservative:bool,pub rows:Vec<Row>,pub summary:Summary,policies:serde_json::Value,fingerprint:String}
pub(super) struct Checked{pub raw:String,pub plan:Plan}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn asset_path(url:&str)->Result<String,String>{
    let p=url.strip_prefix("db://").ok_or("FC4 asset path must be a db URL")?;
    if !p.starts_with("assets/")||p.len()>512||p.contains(['\\',':'])||p.split('/').any(|s|s.is_empty()||s=="."||s==".."||s.chars().any(char::is_control)){return Err("FC4 invalid asset path".into())}
    Ok(p.into())
}
fn inventory(audit:&BundleReport)->Result<Vec<Asset>,String>{
    let mut rows:Vec<_>=audit.assets.iter().filter(|a|a.bundle!="editor-only"&&!script_asset(a)).map(|a|
        Ok(Asset{path:asset_path(&a.url)?,uuid:a.uuid.clone(),bundle:a.bundle.clone(),bytes:a.bytes})).collect::<Result<_,String>>()?;
    rows.sort_by(|a,b|a.path.encode_utf16().cmp(b.path.encode_utf16()));
    if rows.len()>4096||rows.windows(2).any(|x|x[0].path==x[1].path)||rows.iter().map(|a|&a.uuid).collect::<BTreeSet<_>>().len()!=rows.len()||
        rows.iter().any(|a|!crate::domain::audio_mixer::uuid_valid(&a.uuid)||!slug(&a.bundle)){return Err("FC4 inventory invalid".into())}Ok(rows)
}
pub(super) fn selected_packs(audit:&BundleReport,selected:&BTreeSet<String>)->Result<BTreeSet<String>,String>{
    let mut result=selected.clone();
    loop{let before=result.len();for id in result.clone(){let b=audit.bundles.iter().find(|b|b.id==id).ok_or("FC4 unknown selected pack")?;result.extend(b.declared.iter().cloned());}
        if result.len()>65{return Err("FC4 pack quota".into())}if result.len()==before{return Ok(result)}}
}
fn summary(rows:&[Row])->Result<Summary,String>{
    let mut source=0u64;let mut retained=0u64;let mut count=0;let mut objects=BTreeMap::new();
    for r in rows{
        source=source.checked_add(r.bytes).ok_or("FC4 source overflow")?;
        if r.decision=="keep"{retained=retained.checked_add(r.bytes).ok_or("FC4 size overflow")?;count+=1;
            if objects.insert(&r.sha256,r.bytes).is_some_and(|n|n!=r.bytes){return Err("FC4 hash/byte conflict".into())}}
    }
    let physical=objects.values().sum::<u64>();
    Ok(Summary{source_bytes:source,retained_bytes:retained,physical_bytes:physical,pruned_bytes:source-retained,deduplicated_bytes:retained-physical,source_count:rows.len(),retained_count:count,object_count:objects.len()})
}
pub(super) fn parse(raw:&str)->Result<Plan,String>{
    if raw.len()>4*1024*1024{return Err("FC4 plan quota".into())}
    let plan:Plan=serde_json::from_str(raw).map_err(|e|format!("FC4 malformed receipt: {e}"))?;
    let suffix=format!(",\"fingerprint\":\"{}\"}}",plan.fingerprint);
    let body=raw.strip_suffix(&suffix).ok_or("FC4 noncanonical plan")?;
    if !sha(&plan.fingerprint)||digest(format!("{body}}}").as_bytes())!=plan.fingerprint{return Err("FC4 receipt fingerprint mismatch".into())}
    if plan.version!=1||plan.status!="physical-resource-plan"||plan.target!="web-webgl2"||!sha(&plan.cache_key)||!sha(&plan.discovery_fingerprint)
        ||plan.rows.len()>4096||plan.rows.windows(2).any(|w|w[0].path.encode_utf16().cmp(w[1].path.encode_utf16()).is_ge())||plan.packs.windows(2).any(|w|w[0]>=w[1])||!plan.packs.iter().all(|p|slug(p))
        ||plan.policies!=serde_json::json!({"shaderVariants":"retain-all-within-reached-source","fontGlyphs":"retain-all-within-reached-font","native":"unqualified-no-native-artifacts","remote":"data-only-preserve-declared-roots"}){
        return Err("FC4 plan schema or policies mismatch".into())
    }
    let mut uuids=BTreeSet::new();
    for row in &plan.rows{
        if !sha(&row.sha256)||!crate::domain::audio_mixer::uuid_valid(&row.uuid)||!uuids.insert(&row.uuid)||!slug(&row.bundle)||asset_path(&format!("db://{}",row.path))?!=row.path||!matches!(row.kind.as_str(),"asset"|"shader"|"font"|"font-page"){
            return Err("FC4 row identity invalid".into())
        }
        if row.decision=="keep"{
            if row.artifact.as_deref()!=Some(format!("resources/shared/{}.bin",row.sha256).as_str())||row.bytes>16*1024*1024||row.reason.root.is_none()||row.reason.kind=="unreachable"{return Err("FC4 kept row invalid".into())}
        }else if row.decision!="prune"||row.artifact.is_some()||row.reason.kind!="unreachable"||row.reason.root.is_some()||row.reason.via.is_some()||plan.conservative||plan.packs.contains(&row.bundle){return Err("FC4 pruned row invalid".into())}
    }
    let kept:BTreeSet<_>=plan.rows.iter().filter(|r|r.decision=="keep").map(|r|r.uuid.as_str()).collect();
    if plan.rows.iter().any(|r|r.dependencies.len()>4096||r.dependencies.windows(2).any(|w|w[0]>=w[1])||r.dependencies.iter().any(|d|!kept.contains(d.as_str()))||r.decision=="prune"&&!r.dependencies.is_empty()){return Err("FC5 resource dependency closure mismatch".into())}
    if !plan.rows.iter().any(|r|r.path==plan.scene&&r.decision=="keep")||summary(&plan.rows)?!=plan.summary||plan.summary.physical_bytes>128*1024*1024{return Err("FC4 measured resource summary mismatch".into())}
    Ok(plan)
}
pub(super) fn evaluate(root:&Path,snapshot:&Snapshot,audit:&BundleReport,url:&str,packs:&BTreeSet<String>,control:&BuildControl)->Result<Checked,String>{
    let assets=inventory(audit)?;let by_id:BTreeMap<_,_>=assets.iter().map(|a|(&a.uuid,&a.path)).collect();
    let edges:Vec<_>=audit.edges.iter().filter_map(|e|Some(Edge{from:by_id.get(&e.from)?.to_string(),to:by_id.get(&e.to)?.to_string()})).collect();
    let scene=asset_path(url)?;
    let request=serde_json::json!({"profile":snapshot.receipt.profile,"scene":scene,"assets":assets,"packs":packs,"edges":edges});
    let raw=crate::infrastructure::feature_profiles::evaluate_resources(root,&request,&snapshot.receipt.cache_key,control)?;
    let plan=parse(&raw)?;
    if plan.profile_id!=snapshot.receipt.profile.id||plan.cache_key!=snapshot.receipt.cache_key||plan.discovery_fingerprint!=snapshot.receipt.discovery.fingerprint||plan.scene!=scene||plan.packs.iter().cloned().collect::<BTreeSet<_>>()!=*packs||
        plan.rows.len()!=assets.len()||!plan.rows.iter().zip(&assets).all(|(a,b)|a.path==b.path&&a.uuid==b.uuid&&a.bundle==b.bundle&&a.bytes==b.bytes){return Err("FC4 plan no longer matches exact saved project".into())}
    let kept:BTreeSet<_>=plan.rows.iter().filter(|a|a.decision=="keep").map(|a|a.uuid.as_str()).collect();
    let selected_bundles:BTreeSet<_>=plan.rows.iter().filter(|a|a.decision=="keep").map(|a|a.bundle.as_str()).chain(packs.iter().map(String::as_str)).collect();
    for issue in &audit.issues{
        if selected_bundles.contains(issue.owner.as_str())||audit.assets.iter().any(|a|a.url==issue.owner&&kept.contains(a.uuid.as_str())){return Err(format!("FC4 required resource audit: {}: {}",issue.kind,issue.detail))}
    }
    for edge in &audit.edges{if kept.contains(edge.from.as_str())&&(!kept.contains(edge.to.as_str())||!plan.rows.iter().find(|r|r.uuid==edge.from).is_some_and(|r|r.dependencies.contains(&edge.to))){return Err("FC4 retained resource lost typed dependency".into())}}
    Ok(Checked{raw,plan})
}
/// Only exact byte aliases are shared. UUID and source bundle remain intact.
pub(super) fn verify_inventory(raw:&str,manifest:&[ResourceRecord],files:&[FileRecord],profile:&str,key:&str,url:&str)->Result<Summary,String>{
    let plan=parse(raw)?;
    if plan.profile_id!=profile||plan.cache_key!=key||plan.scene!=asset_path(url)?{return Err("FC4 output binding mismatch".into())}
    let expected:BTreeMap<_,_>=plan.rows.iter().filter(|r|r.decision=="keep").map(|r|(&r.uuid,r)).collect();
    let mut aliases=BTreeSet::new();let mut objects=BTreeMap::new();
    for m in manifest{
        let r=expected.get(&m.uuid).ok_or("FC4 unplanned resource alias")?;
        if !aliases.insert(&m.uuid)||m.url!=format!("db://{}",r.path)||m.bundle!=r.bundle||m.sha256!=r.sha256||m.bytes!=r.bytes||Some(&m.path)!=r.artifact.as_ref(){return Err("FC4 alias metadata drift".into())}
        objects.insert(m.path.as_str(),(m.bytes,m.sha256.as_str()));
    }
    if aliases.len()!=expected.len(){return Err("FC4 missing resource alias".into())}
    let actual:BTreeMap<_,_>=files.iter().filter(|f|f.path.starts_with("resources/")).map(|f|(f.path.as_str(),(f.bytes,f.sha256.as_str()))).collect();
    if actual!=objects||actual.len()!=plan.summary.object_count{return Err("FC4 actual resource object inventory mismatch".into())}
    Ok(plan.summary)
}
/// Do not infer native support from arbitrary file names. Check obvious
/// executable formats at the actual Web artifact boundary as well.
pub(super) fn reject_native(path:&str,bytes:&[u8])->Result<(),String>{
    let low=path.to_ascii_lowercase();let ext=low.rsplit('.').next().unwrap_or("");
    if matches!(ext,"dll"|"exe"|"so"|"dylib"|"node"|"wasm"|"a"|"lib"|"o"|"obj"|"jar"|"dex"|"apk"|"aar"|"ipa")
        ||[b"\0asm".as_slice(),b"\x7fELF",b"MZ",b"\xfe\xed\xfa\xce",b"\xfe\xed\xfa\xcf",b"\xce\xfa\xed\xfe",b"\xcf\xfa\xed\xfe",b"\xca\xfe\xba\xbe",b"\xbe\xba\xfe\xca",b"!<arch>\n"].iter().any(|magic|bytes.starts_with(magic)){
        return Err(format!("FC4 native/WASM payload not admitted: {path}"))
    }Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    fn sealed(body:&serde_json::Value)->String{
        let raw=serde_json::to_string(body).unwrap();let digest=digest(raw.as_bytes());
        format!("{},\"fingerprint\":\"{}\"}}",raw.strip_suffix('}').unwrap(),digest)
    }
    #[test]
    fn exact_content_alias_inventory_rejects_missing_or_unplanned_objects(){
        let id="11111111-1111-1111-1111-111111111111";let key="a".repeat(64);let hash=digest(b"abc");let path=format!("resources/shared/{hash}.bin");
        let body=serde_json::json!({"version":1,"status":"physical-resource-plan","target":"web-webgl2","profileId":"fc4","cacheKey":key,"discoveryFingerprint":"b".repeat(64),"scene":"assets/live.scene","packs":[],"conservative":false,
            "rows":[{"path":"assets/live.scene","uuid":id,"bundle":"main","bytes":3,"sha256":hash,"kind":"asset","decision":"keep","reason":{"kind":"selected-scene","via":null,"root":"assets/live.scene"},"artifact":path}],
            "summary":{"sourceBytes":3,"retainedBytes":3,"physicalBytes":3,"prunedBytes":0,"deduplicatedBytes":0,"sourceCount":1,"retainedCount":1,"objectCount":1},
            "policies":{"shaderVariants":"retain-all-within-reached-source","fontGlyphs":"retain-all-within-reached-font","native":"unqualified-no-native-artifacts","remote":"data-only-preserve-declared-roots"}});
        let raw=sealed(&body);
        let m=ResourceRecord{uuid:id.into(),url:"db://assets/live.scene".into(),bundle:"main".into(),path:path.clone(),bytes:3,sha256:hash.clone()};
        let f=FileRecord{path,bytes:3,sha256:hash};
        let verify=|m:&[ResourceRecord],f:&[FileRecord]|verify_inventory(&raw,m,f,"fc4",&key,"db://assets/live.scene");
        assert_eq!(verify(&[m.clone()],&[f.clone()]).unwrap().physical_bytes,3);
        assert!(verify(&[],&[f.clone()]).is_err());assert!(verify(&[m.clone()],&[]).is_err());
        let bad=ResourceRecord{url:"db://assets/other.scene".into(),..m.clone()};assert!(verify(&[bad],&[f.clone()]).is_err());
        let extra=FileRecord{path:"resources/shared/other.bin".into(),..f.clone()};assert!(verify(&[m],&[f,extra]).is_err());
        let stale=raw.replace("physical-resource-plan","physical-resource-fake");assert!(parse(&stale).is_err());
        assert!(reject_native("x.png",b"\0asm\x01\0\0\0").is_err());assert!(reject_native("x.dll",b"other").is_err());assert!(reject_native("x.png",b"\x89PNG").is_ok());
    }
}
