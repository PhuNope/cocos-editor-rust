//! EV5 compiled native event package: exact native import closure and ABI
//! requirements derived from exported documents, not mutable display names.
use std::collections::{BTreeMap,BTreeSet};
use serde_json::{Value as J,json};
use sha2::{Digest,Sha256};
use crate::domain::{semantic::SemanticIndex,signals::serializable_event as ev};
pub const ABI:&str="cocos-native-event-production-v1";
pub const LOADER:&str=include_str!("../../data/templates/native-event-loader.mjs");
const MAX_FILE:usize=32*1024*1024;
const MAX_PACKAGE:usize=128*1024*1024;
pub(crate) fn hash(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn json_bytes(value:&J)->Result<Vec<u8>,String>{serde_json::to_vec(value).map_err(|e|e.to_string())}
fn uuid(s:&str)->bool{crate::infrastructure::scene_export::managed::native_uuid_valid(s)}
fn kind(k:ev::TargetKind)->&'static str{match k{ev::TargetKind::Component=>"component",ev::TargetKind::Scriptable=>"scriptable",ev::TargetKind::Static=>"static"}}
pub struct PackageInput<'a>{
    pub index:&'a SemanticIndex,pub fingerprint:&'a str,pub optimized:bool,
    pub code:&'a str,pub source_map:&'a str,pub startup:&'a str,
    pub host_classes:&'a BTreeMap<String,String>,pub imports:&'a [(String,Vec<J>)],
}
#[derive(Default)]
pub(crate) struct Requirements{
    pub(crate) methods:BTreeSet<(String,String,String)>,pub(crate) converters:BTreeSet<String>,pub(crate) events:BTreeSet<String>,pub(crate) usage:Vec<J>,
}
pub(crate) fn visit_wire(value:&J,path:&str,asset:&str,host:&str,index:&SemanticIndex,req:&mut Requirements,depth:usize)->Result<(),String>{
    if depth>64{return Err(format!("EV5 wire depth: {path}"))}
    if value["t"]=="event"{
        let doc:ev::Document=serde_json::from_value(value["v"].clone()).map_err(|e|format!("EV5 {asset} {path}: {e}"))?;
        let cat=index.event_catalog().ok_or("EV5 callable catalog missing")?;
        let doc=cat.validate_document(&doc).map_err(|e|format!("EV5 {asset} {host} {path}: {e}"))?;
        req.events.insert(doc.declaration.event_id.clone());
        for row in doc.bindings{
            if req.usage.len()>=100_000{return Err("EV5 usage budget exceeded".into())}
            req.methods.insert((row.method.id.clone(),row.method.signature_id.clone(),kind(row.target.kind).into()));
            let converters=row.arguments.iter().filter_map(|a|match a{ev::Argument::Converted{converter_id,..}=>Some(converter_id.clone()),_=>None}).collect::<Vec<_>>();
            req.converters.extend(converters.iter().cloned());
            req.usage.push(json!({"asset":asset,"host":host,"field":path,"eventId":doc.declaration.event_id,"listenerId":row.listener_id,
                "enabled":row.enabled,"methodId":row.method.id,"signatureId":row.method.signature_id,"target":row.target,"converters":converters}));
        }
        return Ok(())
    }
    match value{
        J::Object(o)=>for (k,v) in o{visit_wire(v,&format!("{path}.{k}"),asset,host,index,req,depth+1)?;},
        J::Array(a)=>for (i,v) in a.iter().enumerate(){visit_wire(v,&format!("{path}[{i}]"),asset,host,index,req,depth+1)?;},
        _=>()
    };Ok(())
}
fn deps(v:&J,asset:&str,known:&BTreeSet<String>,depth:usize)->Result<(),String>{
    if depth>64{return Err("EV5 native table depth exceeded".into())}
    if let Some(id)=v.get("__uuid__"){
        let id=id.as_str().ok_or("EV5 invalid native asset UUID")?;
        if !known.contains(id){return Err(format!("EV5 native dependency {id} required by {asset} is not packaged; import it into a supported native asset package before building"));}
    }
    match v{J::Array(a)=>for x in a{deps(x,asset,known,depth+1)?},J::Object(m)=>for x in m.values(){deps(x,asset,known,depth+1)?},_=>()};Ok(())
}
/// All native record/value class identities are admission capabilities.
pub(crate) fn collect_native_types(v:&J,out:&mut BTreeSet<String>){
    if let Some(ty)=v.get("__type__").and_then(J::as_str){out.insert(ty.into());}
    match v{J::Array(a)=>for x in a{collect_native_types(x,out)},J::Object(m)=>for x in m.values(){collect_native_types(x,out)},_=>()}
}
pub fn assemble(input:PackageInput<'_>)->Result<BTreeMap<String,Vec<u8>>,String>{
    let catalog=input.index.event_catalog().ok_or("EV5 target event registry missing")?;
    if !input.index.binding_ready()||input.fingerprint.len()!=64||!input.fingerprint.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))||input.code.is_empty()||input.source_map.is_empty(){
        return Err("Invalid checked EV5 compiler result".into())
    }
    let expected=input.index.classes().filter(|c|!c.is_abstract).map(|c|(c.class_id.clone(),c.class_id.clone())).collect::<BTreeMap<_,_>>();
    if &expected!=input.host_classes{return Err("EV5 host class map must match exact generated registration IDs".into())}
    let known=input.imports.iter().map(|(u,_)|u.clone()).collect::<BTreeSet<_>>();
    if known.len()!=input.imports.len()||known.len()>4096||!known.contains(input.startup)||known.iter().any(|x|!uuid(x)){return Err("Invalid, duplicate or missing EV5 import identity".into())}
    let mut files=BTreeMap::<String,Vec<u8>>::new();
    files.insert("bundle.mjs".into(),input.code.as_bytes().to_vec());
    files.insert("bundle.mjs.map".into(),input.source_map.as_bytes().to_vec());
    files.insert("event-catalog.json".into(),serde_json::to_vec(catalog.wire()).map_err(|e|e.to_string())?);
    files.insert("loader.mjs".into(),LOADER.as_bytes().to_vec());
    files.insert("content-loader.mjs".into(),include_str!("../../data/templates/native-event-content-loader.mjs").as_bytes().to_vec());
    let mut req=Requirements::default();let mut assets=Vec::new();
    let mut native_types=input.host_classes.keys().cloned().collect::<BTreeSet<_>>();
    native_types.extend(["cc.SceneAsset","cc.Prefab","cc.ManagedScriptableAsset","cc.JsonAsset"].into_iter().map(str::to_owned));
    let mut imports=input.imports.iter().collect::<Vec<_>>();imports.sort_by(|a,b|a.0.cmp(&b.0));
    for (id,table) in imports{
        crate::domain::signals::retired_admission::reject_json(&J::Array(table.clone()))?;
        let ty=table.first().and_then(|v|v["__type__"].as_str()).ok_or("Missing native asset root")?;
        if !matches!(ty,"cc.SceneAsset"|"cc.Prefab"|"cc.ManagedScriptableAsset"|"cc.JsonAsset")||id==input.startup&&ty!="cc.SceneAsset"{return Err(format!("EV5 unsupported native asset root: {id} {ty}"))}
        if table.len()>100_000{return Err("EV5 native table row quota exceeded".into())}
        for (i,record) in table.iter().enumerate(){
            deps(record,id,&known,0)?;collect_native_types(record,&mut native_types);
            if let Some(raw)=record["_managedGraphDocument"].as_str().filter(|s|!s.is_empty()){
                let envelope:J=serde_json::from_str(raw).map_err(|e|format!("EV5 native envelope {id}: {e}"))?;
                let host=envelope["host"].as_str().ok_or("Missing native host")?;
                visit_wire(&envelope["document"],&format!("table[{i}]"),id,host,input.index,&mut req,0)?;
            }
        }
        let path=format!("import/{}/{}.json",&id[..2],id);
        files.insert(path.clone(),serde_json::to_vec(table).map_err(|e|e.to_string())?);
        assets.push(json!({"uuid":id,"path":path,"classId":ty}));
    }
    files.insert("usage.json".into(),json_bytes(&json!({"version":1,"uses":req.usage}))?);
    let capability=json!({"version":1,"abi":"cocos-native-event-content-capabilities-v1","registryAbi":1,
        "fingerprint":input.fingerprint,"catalogSha256":hash(&files["event-catalog.json"]),
        "semantic":input.index.content_metadata(),"nativeTypes":native_types,
        "features":["content","core","remote-content","serialization","serialized-events","serialized-event-content"],
        "preserveRemoteEvents":true});
    let capability_bytes=json_bytes(&capability)?;let capability_sha=hash(&capability_bytes);
    files.insert("content-capabilities.json".into(),capability_bytes);
    let mut total=0usize;let mut artifacts=Vec::new();
    for (name,bytes) in &files{total=total.checked_add(bytes.len()).ok_or("EV5 byte quota")?;
        if bytes.is_empty()||bytes.len()>MAX_FILE||total>MAX_PACKAGE{return Err("EV5 package byte quota exceeded".into())}
        artifacts.push(json!({"path":name,"bytes":bytes.len(),"sha256":hash(bytes)}));
    }
    let methods=req.methods.into_iter().map(|(id,sig,k)|json!({"id":id,"signatureId":sig,"kind":k})).collect::<Vec<_>>();
    let manifest=json!({"version":1,"abi":ABI,"registryAbi":1,"fingerprint":input.fingerprint,"optimized":input.optimized,
        "startupScene":input.startup,"hostRuntimeClasses":input.host_classes,"assets":assets,
        "requiredMethods":methods,"requiredConverters":req.converters,"requiredEvents":req.events,"artifacts":artifacts,
        "bootstrapExport":"initializeNativeManagedRuntime","compilerInPlayer":false,"contentCapabilitySha256":capability_sha});
    files.insert("manifest.json".into(),json_bytes(&manifest)?);
    Ok(files)
}
pub fn write_package(directory:&std::path::Path,files:&BTreeMap<String,Vec<u8>>)->Result<(),String>{
    use std::{fs,io::Write};
    for (name,bytes) in files{
        let path=directory.join(name);fs::create_dir_all(path.parent().ok_or("Missing package parent")?).map_err(|e|e.to_string())?;
        fs::OpenOptions::new().create_new(true).write(true).open(&path).and_then(|mut f|f.write_all(bytes)).map_err(|e|format!("{}: {e}",path.display()))?;
    }Ok(())
}
