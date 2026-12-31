//! EV6 offline data-only content assembly. Base capability metadata and
//! exact catalog are the authority; candidate code is never included.
use std::{collections::{BTreeMap,BTreeSet},fs,path::Path};
use serde_json::{Value as J,json};
use crate::{domain::{semantic::{SemanticDocument,SemanticIndex,managed_document::{ManagedDocument,OwnerScope,ExternalRefKind},managed_authoring::class_assignable},signals::callable_catalog::Wire},
    infrastructure::{native_event_package::{hash,visit_wire,Requirements},scene_export::managed::native_uuid_valid}};
const MAX_FILE:u64=32*1024*1024;
const MAX_TOTAL:u64=128*1024*1024;
pub const ABI:&str="cocos-native-event-content-v1";
pub fn valid_name(v:&str)->bool{!v.is_empty()&&v.len()<=128&&v.as_bytes()[0].is_ascii_alphanumeric()&&v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))&&v!="."&&v!=".."&&!v.ends_with('.')}
fn sha_valid(v:&str)->bool{v.len()==64&&v.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn path_for(id:&str)->String{format!("import/{}/{}.json",&id[..2],id)}
fn field<'a>(v:&'a J,k:&str)->Result<&'a str,String>{v[k].as_str().ok_or_else(||format!("Missing EV6 field {k}"))}
fn list<'a>(v:&'a J,k:&str)->Result<&'a Vec<J>,String>{v[k].as_array().ok_or_else(||format!("Missing EV6 array {k}"))}
fn plain_read(root:&Path,relative:&str,limit:u64)->Result<Vec<u8>,String>{
    let mut path=root.to_path_buf();
    for part in relative.split('/'){
        if part.is_empty()||part=="."||part==".."||part.contains(['\\',':']){return Err("EV6 unsafe artifact path".into())}
        path.push(part);let meta=fs::symlink_metadata(&path).map_err(|e|format!("{}: {e}",path.display()))?;
        if meta.file_type().is_symlink(){return Err("EV6 symlink artifact rejected".into())}
        #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("EV6 reparse-point artifact rejected".into())}}
    }
    use std::io::Read;
    let meta=fs::symlink_metadata(&path).map_err(|e|e.to_string())?;
    if !meta.is_file()||meta.len()>limit{return Err(format!("EV6 invalid/oversized artifact {relative}"))}
    let mut bytes=Vec::new();fs::File::open(&path).and_then(|f|f.take(limit+1).read_to_end(&mut bytes)).map_err(|e|e.to_string())?;
    if bytes.len() as u64>limit{return Err("EV6 artifact byte limit".into())}
    Ok(bytes)
}
fn decode(bytes:&[u8])->Result<J,String>{serde_json::from_slice(bytes).map_err(|e|e.to_string())}
struct Asset{ty:String,bytes:Vec<u8>,table:Vec<J>}
struct Package{manifest_hash:String,cap_hash:String,cap:J,index:SemanticIndex,assets:BTreeMap<String,Asset>}
fn read_package(root:&Path)->Result<Package,String>{
    let meta=fs::symlink_metadata(root).map_err(|e|e.to_string())?;
    if !meta.is_dir()||meta.file_type().is_symlink(){return Err("EV6 package must be a plain directory".into())}
    let raw=plain_read(root,"manifest.json",8*1024*1024)?;let manifest=decode(&raw)?;
    if manifest["version"]!=1||manifest["abi"]!="cocos-native-event-production-v1"||manifest["registryAbi"]!=1||manifest["compilerInPlayer"]!=false{return Err("EV6 expected verified native production package".into())}
    let mut verified=BTreeMap::new();let mut total=0;
    let static_paths=["bundle.mjs","bundle.mjs.map","event-catalog.json","loader.mjs","usage.json","content-capabilities.json","content-loader.mjs"];
    let assets=list(&manifest,"assets")?;if assets.len()>4096{return Err("EV6 asset quota".into())}
    let mut allowed=static_paths.iter().map(|s|s.to_string()).collect::<BTreeSet<_>>();
    for a in assets{
        let id=field(a,"uuid")?;if !native_uuid_valid(id)||field(a,"path")?!=path_for(id)||!allowed.insert(path_for(id)){return Err("EV6 invalid/duplicate native asset".into())}
    }
    for a in list(&manifest,"artifacts")?{
        let path=field(a,"path")?;let digest=field(a,"sha256")?;let size=a["bytes"].as_u64().ok_or("EV6 invalid artifact bytes")?;
        if !allowed.contains(path)||verified.contains_key(path)||!sha_valid(digest)||size==0||size>MAX_FILE{return Err(format!("EV6 invalid artifact {path}"))}
        total+=size;if total>MAX_TOTAL{return Err("EV6 package byte budget".into())}
        let bytes=plain_read(root,path,size)?;
        if bytes.len() as u64!=size||hash(&bytes)!=digest{return Err(format!("EV6 package hash mismatch {path}"))}
        verified.insert(path.to_owned(),bytes);
    }
    if verified.len()!=allowed.len(){return Err("EV6 incomplete artifact inventory".into())}
    let cap_bytes=verified.get("content-capabilities.json").ok_or("Rebuild base/candidate with EV6 capability metadata")?;
    let cap_hash=hash(cap_bytes);let cap=decode(cap_bytes)?;
    let catalog_bytes=verified.get("event-catalog.json").ok_or("EV6 missing catalog")?;
    if manifest["contentCapabilitySha256"]!=cap_hash||cap["version"]!=1||cap["abi"]!="cocos-native-event-content-capabilities-v1"||cap["registryAbi"]!=1||cap["fingerprint"]!=manifest["fingerprint"]||cap["catalogSha256"]!=hash(catalog_bytes)||cap["preserveRemoteEvents"]!=true{return Err("EV6 incompatible capability manifest; rebuild player with preserved content registry".into())}
    let doc:SemanticDocument=serde_json::from_value(cap["semantic"].clone()).map_err(|e|e.to_string())?;
    let catalog:Wire=serde_json::from_slice(catalog_bytes).map_err(|e|e.to_string())?;
    let index=SemanticIndex::from_content_metadata(doc,catalog)?;
    let mut parsed=BTreeMap::new();
    for a in assets{
        let id=field(a,"uuid")?.to_owned();let ty=field(a,"classId")?.to_owned();
        if !matches!(ty.as_str(),"cc.SceneAsset"|"cc.Prefab"|"cc.ManagedScriptableAsset"|"cc.JsonAsset"){return Err("EV6 unsupported content class".into())}
        let bytes=verified.remove(&path_for(&id)).ok_or("EV6 missing native table")?;
        let table:Vec<J>=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
        crate::domain::signals::retired_admission::reject_json(&J::Array(table.clone()))?;
        if table.is_empty()||table.len()>100_000||table[0]["__type__"]!=ty{return Err("EV6 native record mismatch".into())}
        parsed.insert(id,Asset{ty,bytes,table});
    }
    Ok(Package{manifest_hash:hash(&raw),cap_hash,cap,index,assets:parsed})
}
fn inspect(v:&J,types:&BTreeSet<String>,deps:&mut BTreeSet<String>,len:usize,depth:usize)->Result<(),String>{
    if depth>64{return Err("EV6 native table depth".into())}
    if let Some(t)=v.get("__type__"){if !t.as_str().is_some_and(|s|types.contains(s)){return Err(format!("EV6 native class not preserved by base: {t}"))}}
    if let Some(id)=v.get("__id__"){if !id.as_u64().is_some_and(|i|i<(len as u64)){return Err("EV6 dangling native object reference".into())}}
    if let Some(id)=v.get("__uuid__"){let id=id.as_str().filter(|s|native_uuid_valid(s)).ok_or("EV6 invalid dependency UUID")?;deps.insert(id.into());}
    match v{J::Array(a)=>for x in a{inspect(x,types,deps,len,depth+1)?},J::Object(o)=>for x in o.values(){inspect(x,types,deps,len,depth+1)?},_=>()};Ok(())
}
pub struct ContentRequest<'a>{pub base:&'a Path,pub candidate:&'a Path,pub roots:&'a [String],pub bundle_id:&'a str,pub publisher:&'a str,pub channel:&'a str,pub sequence:u64}
pub fn assemble(request:ContentRequest<'_>)->Result<BTreeMap<String,Vec<u8>>,String>{
    if ![request.bundle_id,request.publisher,request.channel].into_iter().all(valid_name)||request.sequence==0||request.sequence>9_007_199_254_740_991||request.roots.is_empty()||request.roots.len()>4096||request.roots.iter().any(|r|!native_uuid_valid(r)){return Err("EV6 invalid content request".into())}
    let base=read_package(request.base)?;let candidate=read_package(request.candidate)?;
    let types=list(&base.cap,"nativeTypes")?.iter().map(|v|v.as_str().map(str::to_owned).ok_or("EV6 invalid native capabilities")).collect::<Result<BTreeSet<_>,_>>()?;
    let roots=request.roots.iter().cloned().collect::<BTreeSet<_>>();
    if roots.len()!=request.roots.len()||roots.iter().any(|id|base.assets.contains_key(id)){return Err("EV6 selected roots must have new UUIDs; existing native assets cannot be replaced in a live player".into())}
    let mut selected=BTreeMap::<String,BTreeSet<String>>::new();let mut base_deps=BTreeSet::new();let mut pending=roots.iter().cloned().collect::<Vec<_>>();
    while let Some(id)=pending.pop(){
        if selected.contains_key(&id)||base_deps.contains(&id){continue}
        if let Some(old)=base.assets.get(&id){
            if candidate.assets.get(&id).is_some_and(|a|a.bytes!=old.bytes){return Err(format!("EV6 immutable base dependency changed: {id}"))}
            base_deps.insert(id);continue
        }
        let a=candidate.assets.get(&id).ok_or_else(||format!("EV6 missing dependency {id}"))?;
        let mut deps=BTreeSet::new();for v in &a.table{inspect(v,&types,&mut deps,a.table.len(),0)?}
        pending.extend(deps.iter().cloned());selected.insert(id,deps);
    }
    let mut req=Requirements::default();let mut files=BTreeMap::new();let mut assets=Vec::new();let mut total=0usize;
    for (id,deps) in &selected{
        let a=&candidate.assets[id];let table=&a.table;
        for (i,row) in table.iter().enumerate(){
            if let Some(raw)=row["_managedGraphDocument"].as_str().filter(|s|!s.is_empty()){
                let env=decode(raw.as_bytes())?;let host=field(&env,"host")?;
                let scope=match field(&env,"scope")?{"scene"=>OwnerScope::Scene,"asset"=>OwnerScope::Asset,_=>return Err("EV6 invalid native owner scope".into())};
                if env["version"]!=1||env["runtimeClass"]!=host||match scope{OwnerScope::Scene=>row["__type__"]!=host,OwnerScope::Asset=>row["__type__"]!="cc.ManagedScriptableAsset"}{return Err("EV6 incompatible native owner identity".into())}
                let doc=ManagedDocument::parse(&serde_json::to_vec(&env["document"]).map_err(|e|e.to_string())?)?;
                let checked=doc.check(&base.index,host,scope).map_err(|e|format!("EV6 asset {id} owner {host}: {e}"))?;
                let refs=list(&env,"references")?;let native=list(row,"_managedGraphReferences")?;
                let mut map=BTreeMap::new();let mut exact=BTreeSet::new();
                if refs.len()!=native.len(){return Err("EV6 native reference array mismatch".into())}
                for (r,n) in refs.iter().zip(native){
                    let k:ExternalRefKind=serde_json::from_value(r["kind"].clone()).map_err(|e|e.to_string())?;
                    let rid=field(r,"id")?.to_owned();let actual=match k{
                        ExternalRefKind::Node|ExternalRefKind::Component=>{
                            let j=n["__id__"].as_u64().ok_or("EV6 invalid native component reference")? as usize;
                            if j==i||!exact.insert(format!("table:{j}")){return Err("EV6 overlapping native reference".into())}
                            field(table.get(j).ok_or("EV6 dangling component")?,"__type__")?.to_owned()
                        },
                        ExternalRefKind::Asset|ExternalRefKind::Scriptable=>{
                            let u=field(n,"__uuid__")?;if field(r,"runtimeUuid")?!=u||!exact.insert(format!("asset:{u}")){return Err("EV6 invalid external UUID".into())}
                            let a=base.assets.get(u).or_else(||candidate.assets.get(u)).ok_or("EV6 unresolved native dependency")?;
                            if k==ExternalRefKind::Scriptable{if a.ty!="cc.ManagedScriptableAsset"{return Err("EV6 incompatible ScriptableObject dependency".into())}let envelope=decode(field(&a.table[0],"_managedGraphDocument")?.as_bytes())?;field(&envelope,"host")?.into()}else{a.ty.clone()}
                        }
                    };
                    if map.insert((k,rid),actual).is_some(){return Err("EV6 duplicate reference identity".into())}
                }
                let mut used=BTreeSet::new();
                for r in checked.report.external_requirements{
                    let key=(r.kind,r.id);let actual=map.get(&key).ok_or("EV6 unresolved typed reference")?;
                    let generic=match r.kind{ExternalRefKind::Node=>r.class_id=="cc.Node"&&actual=="cc.Node",ExternalRefKind::Component=>r.class_id=="cc.Component"&&actual!="cc.Node"&&!actual.ends_with("Asset"),ExternalRefKind::Asset=>r.class_id=="cc.Asset",ExternalRefKind::Scriptable=>matches!(r.class_id.as_str(),"cc.ScriptableObject"|"ScriptableObject")};
                    if !generic&&!class_assignable(&base.index,actual,&r.class_id){return Err(format!("EV6 incompatible typed target {actual} → {}",r.class_id))}
                    used.insert(key);
                }
                if used.len()!=map.len(){return Err("EV6 unused native reference".into())}
                visit_wire(&env["document"],&format!("table[{i}]"),id,host,&base.index,&mut req,0)?;
            }
        }
        total+=a.bytes.len();if total as u64>MAX_TOTAL{return Err("EV6 content byte quota".into())}
        let path=path_for(id);files.insert(path.clone(),a.bytes.clone());
        assets.push(json!({"uuid":id,"path":path,"classId":a.ty,"bytes":a.bytes.len(),"sha256":hash(&a.bytes),"dependencies":deps}));
    }
    let required=req.methods.into_iter().map(|(id,sig,k)|json!({"id":id,"signatureId":sig,"kind":k})).collect::<Vec<_>>();
    let manifest=json!({"version":1,"abi":ABI,"registryAbi":1,"baseManifestSha256":base.manifest_hash,"capabilitySha256":base.cap_hash,
        "bundleId":request.bundle_id,"publisher":request.publisher,"channel":request.channel,"sequence":request.sequence,"roots":roots,"assets":assets,
        "baseDependencies":base_deps,"requiredMethods":required,"requiredConverters":req.converters,"requiredEvents":req.events,
        "requiredFeatures":["content","core","remote-content","serialization","serialized-event-content","serialized-events"],"uses":req.usage});
    files.insert("manifest.json".into(),serde_json::to_vec(&manifest).map_err(|e|e.to_string())?);
    Ok(files)
}
